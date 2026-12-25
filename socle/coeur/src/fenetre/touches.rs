//! Rend les touches du clavier à la page quand une fenêtre interne de WebView2 les retient.
//!
//! WebView2 garde, sous la fenêtre qui reçoit le clavier, une fenêtre interne pour les outils d'accessibilité. Quand un
//! de ces outils actionne un bouton (« Entrée » sous le Narrateur, par exemple), Windows donne parfois les touches à
//! cette fenêtre-là : la page n'entend plus ni Échap, ni Entrée, ni Tab, jusqu'au prochain clic. Mesuré dans Windows
//! Sandbox : 2 ouvertures de dialogue sur 60 sous le Narrateur, aucune sur 120 au clavier seul.
//!
//! Windows prévient le socle de chaque changement de foyer dans WebView2, et de lui seul. Les touches reviennent alors
//! à la fenêtre mère ; l'élément choisi dans la page ne change pas. Rien ne tourne entre deux changements.

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_OBJECT_FOCUS, GUITHREADINFO, GetClassNameW, GetGUIThreadInfo, GetParent, WINEVENT_OUTOFCONTEXT,
};

/// La fenêtre interne, par sa classe.
const INTERNE: &str = "Chrome_RenderWidgetHostHWND";

/// Les retours permis dans une même [`PERIODE`]. Un outil qui reprendrait les touches à chaque retour ferait sinon
/// tourner la fenêtre sans fin.
const RETOURS: u32 = 5;
const PERIODE: Duration = Duration::from_secs(1);

thread_local! {
    /// Le processus de WebView2 déjà suivi : toutes les fenêtres de l'appli partagent le même.
    static SUIVI: Cell<u32> = const { Cell::new(0) };
    static MESURE: RefCell<Mesure> = const { RefCell::new(Mesure { debut: None, retours: 0 }) };
}

/// Compte les retours de la période en cours.
struct Mesure {
    debut: Option<Instant>,
    retours: u32,
}

impl Mesure {
    fn permet(&mut self, maintenant: Instant) -> bool {
        if self
            .debut
            .is_none_or(|debut| maintenant.duration_since(debut) >= PERIODE)
        {
            self.debut = Some(maintenant);
            self.retours = 0;
        }
        self.retours += 1;
        self.retours <= RETOURS
    }
}

/// Suit le foyer dans ce processus de WebView2, jusqu'à la fin de l'appli. À appeler sur le fil de la fenêtre : c'est à
/// lui que Windows remet ses avis. Un processus déjà suivi ne l'est pas deux fois.
///
/// # Errors
/// Windows a refusé l'abonnement.
pub(super) fn suivre(processus: u32) -> windows::core::Result<()> {
    if SUIVI.get() == processus {
        return Ok(());
    }
    // SAFETY : `au_foyer` a la signature attendue et vit autant que le programme ; Windows l'appelle sur ce fil, par sa
    // file de messages. L'abonnement prend fin avec le fil.
    #[allow(unsafe_code)]
    let abonnement = unsafe {
        SetWinEventHook(
            EVENT_OBJECT_FOCUS,
            EVENT_OBJECT_FOCUS,
            None,
            Some(au_foyer),
            processus,
            0,
            WINEVENT_OUTOFCONTEXT,
        )
    };
    if abonnement.is_invalid() {
        return Err(windows::core::Error::from_thread());
    }
    SUIVI.set(processus);
    Ok(())
}

/// Le foyer vient de changer dans WebView2. Cet avis vaut aussi pour un élément de la page : seules comptent les
/// touches réellement servies à la fenêtre interne.
#[allow(unsafe_code)]
unsafe extern "system" fn au_foyer(
    _abonnement: HWINEVENTHOOK,
    _evenement: u32,
    fenetre: HWND,
    _objet: i32,
    _enfant: i32,
    fil: u32,
    _heure: u32,
) {
    if est_interne(fenetre)
        && servie(fil) == Some(fenetre)
        && MESURE.with_borrow_mut(|mesure| mesure.permet(Instant::now()))
    {
        rendre(fenetre);
    }
}

fn est_interne(fenetre: HWND) -> bool {
    let mut nom = [0_u16; 64];
    // SAFETY : le tampon est à nous, et sa taille est passée avec lui ; une fenêtre disparue rend zéro.
    #[allow(unsafe_code)]
    let lus = unsafe { GetClassNameW(fenetre, &mut nom) };
    usize::try_from(lus)
        .ok()
        .and_then(|lus| nom.get(..lus))
        .is_some_and(|nom| String::from_utf16_lossy(nom) == INTERNE)
}

/// La fenêtre de ce fil qui reçoit les touches.
fn servie(fil: u32) -> Option<HWND> {
    let mut infos = GUITHREADINFO {
        cbSize: u32::try_from(size_of::<GUITHREADINFO>()).ok()?,
        ..Default::default()
    };
    // SAFETY : `infos` est à nous, et porte sa taille, comme Windows le demande.
    #[allow(unsafe_code)]
    unsafe { GetGUIThreadInfo(fil, &raw mut infos) }.ok()?;
    (!infos.hwndFocus.is_invalid()).then_some(infos.hwndFocus)
}

/// Un refus laisse les choses comme elles étaient : le prochain clic dans la page les remet en ordre.
fn rendre(interne: HWND) {
    // SAFETY : une fenêtre disparue rend une erreur. WebView2 est posé dans la fenêtre de l'appli : leurs fils partagent
    // la même file de saisie, ce que `SetFocus` demande.
    #[allow(unsafe_code)]
    unsafe {
        if let Ok(mere) = GetParent(interne) {
            let _ = SetFocus(Some(mere));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, MSG, PM_REMOVE, PeekMessageW,
        RegisterClassW, WINDOW_EX_STYLE, WINDOW_STYLE, WNDCLASSW, WS_CHILD, WS_POPUP,
    };
    use windows::core::{HSTRING, PCWSTR};

    #[allow(unsafe_code)]
    unsafe extern "system" fn procedure(
        fenetre: HWND,
        message: u32,
        w: windows::Win32::Foundation::WPARAM,
        l: windows::Win32::Foundation::LPARAM,
    ) -> windows::Win32::Foundation::LRESULT {
        // SAFETY : les arguments sont ceux que Windows vient de donner.
        unsafe { DefWindowProcW(fenetre, message, w, l) }
    }

    /// Une fenêtre jamais affichée, de cette classe.
    #[allow(unsafe_code)]
    fn fenetre(classe: &str, mere: Option<HWND>) -> HWND {
        let classe = HSTRING::from(classe);
        let definition = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            lpszClassName: PCWSTR(classe.as_ptr()),
            ..Default::default()
        };
        let style: WINDOW_STYLE = if mere.is_some() { WS_CHILD } else { WS_POPUP };
        // SAFETY : la classe et son nom vivent pendant les deux appels ; la fenêtre est détruite par le test.
        unsafe {
            RegisterClassW(&raw const definition);
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                &classe,
                PCWSTR::null(),
                style,
                0,
                0,
                10,
                10,
                mere,
                None,
                None,
                None,
            )
            .unwrap()
        }
    }

    /// Donne les touches à cette fenêtre, laisse Windows remettre ses avis, et rend celle qui les a ensuite.
    #[allow(unsafe_code)]
    fn donner(cible: HWND) -> HWND {
        // SAFETY : les fenêtres et le message sont à ce fil.
        unsafe {
            SetFocus(Some(cible)).ok();
            let fin = Instant::now() + Duration::from_millis(500);
            while Instant::now() < fin {
                let mut message = MSG::default();
                while PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&raw const message);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            servie(windows::Win32::System::Threading::GetCurrentThreadId()).unwrap()
        }
    }

    #[test]
    #[allow(unsafe_code)]
    fn les_touches_de_la_fenetre_interne_reviennent_a_sa_mere() {
        let haut = fenetre("AriaEssaiHaut", None);
        let page = fenetre("AriaEssaiPage", Some(haut));
        let interne = fenetre(INTERNE, Some(page));
        let voisine = fenetre("AriaEssaiVoisine", Some(page));
        assert_eq!(donner(interne), interne, "sans le suivi, elle les garde");
        assert_eq!(donner(page), page);

        suivre(std::process::id()).unwrap();
        assert_eq!(donner(interne), page, "suivie, elle les rend à la page");
        assert_eq!(donner(voisine), voisine, "une autre fenêtre les garde");
        // SAFETY : la fenêtre est à ce fil ; ses filles partent avec elle.
        unsafe { DestroyWindow(haut) }.unwrap();
    }

    #[test]
    fn un_outil_qui_reprend_les_touches_sans_cesse_finit_par_les_garder() {
        let depart = Instant::now();
        let mut mesure = Mesure {
            debut: None,
            retours: 0,
        };
        for _ in 0..RETOURS {
            assert!(mesure.permet(depart));
        }
        assert!(!mesure.permet(depart + Duration::from_millis(999)));
        assert!(
            mesure.permet(depart + PERIODE),
            "la période suivante repart de zéro"
        );
    }
}
