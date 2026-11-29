//! Public Windows accessibility only. Never reads text/value patterns, chat titles,
//! documents, files, credentials, databases, notification bodies or app endpoints.
use crate::activities::chatgpt_desktop::{add_label, trusted_family, Snapshot, LABELS};
use windows::core::{Interface, Result, BOOL, BSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows::Win32::Storage::Packaging::Appx::GetPackageFamilyName;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, IsIconic, IsWindowVisible};

fn trusted_process(pid: u32) -> bool {
    unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let mut family = [0u16; 256];
        let mut len = family.len() as u32;
        let result = GetPackageFamilyName(process, &mut len, Some(PWSTR(family.as_mut_ptr())));
        let _ = CloseHandle(process);
        result.is_ok() && len > 0 && len <= family.len() as u32 && trusted_family(&String::from_utf16_lossy(&family[..len as usize - 1]))
    }
}

fn app_windows() -> Vec<HWND> {
    unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> BOOL {
        if unsafe { IsWindowVisible(hwnd) }.as_bool() && !unsafe { IsIconic(hwnd) }.as_bool() {
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
            if trusted_process(pid) {
                unsafe { &mut *(data.0 as *mut Vec<HWND>) }.push(hwnd);
            }
        }
        true.into()
    }
    let mut out = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut out as *mut Vec<HWND> as isize));
    }
    out
}

pub struct DesktopReader {
    automation: IUIAutomation,
    statuses: IUIAutomationCondition,
    labels: IUIAutomationCondition,
    stop: IUIAutomationCondition,
}

impl DesktopReader {
    /// Caller initializes a dedicated MTA; never call UIA from Pebbly's UI thread.
    pub fn new() -> Result<Self> {
        unsafe {
            let timed: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            timed.SetConnectionTimeout(1000)?;
            timed.SetTransactionTimeout(1500)?;
            let automation: IUIAutomation = timed.cast()?;
            let named = |names: &[&str]| -> Result<IUIAutomationCondition> {
                let mut condition = automation.CreateFalseCondition()?;
                for name in names {
                    let next = automation.CreatePropertyCondition(UIA_NamePropertyId, &VARIANT::from(BSTR::from(*name)))?;
                    condition = automation.CreateOrCondition(&condition, &next)?;
                }
                Ok(condition)
            };
            let statuses = automation.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_StatusBarControlTypeId.0))?;
            let labels = named(LABELS)?;
            let buttons = automation.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ButtonControlTypeId.0))?;
            let stop = automation.CreateAndCondition(&buttons, &named(&["Stop", "Stop generating"])?)?;
            Ok(Self {
                automation,
                statuses,
                labels,
                stop,
            })
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        let mut out = Snapshot::default();
        for hwnd in app_windows().into_iter().take(8) {
            match unsafe { self.window(hwnd) } {
                Ok(s) => {
                    if !s.readable {
                        continue;
                    }
                    out.readable = true;
                    out.windows += 1;
                    out.working += s.working;
                    out.thinking += s.thinking;
                    out.attention += s.attention;
                    out.completed += s.completed;
                    out.failed += s.failed;
                }
                Err(_) => {
                    // A failed scan must not manufacture an ended/completed transition.
                    return Snapshot::default();
                }
            }
        }
        out
    }

    unsafe fn window(&self, hwnd: HWND) -> Result<Snapshot> {
        unsafe {
            let root = self.automation.ElementFromHandle(hwnd)?;
            // Ignore native menus/auxiliary windows. A real rendered app document
            // must be present, otherwise a minimized main window could look idle.
            let document = self
                .automation
                .CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_DocumentControlTypeId.0))?;
            let Ok(document) = root.FindFirst(TreeScope_Descendants, &document) else {
                return Ok(Snapshot::default());
            };
            if document.CurrentIsOffscreen()?.as_bool() {
                return Ok(Snapshot::default());
            }
            let mut out = Snapshot {
                readable: true,
                ..Default::default()
            };
            let statuses = root.FindAll(TreeScope_Descendants, &self.statuses)?;
            let count = statuses.Length()?;
            if count > 512 {
                return Err(windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL));
            }
            for i in 0..count {
                let status = statuses.GetElement(i)?;
                if status.CurrentIsOffscreen()?.as_bool() {
                    continue;
                }
                let name = status.CurrentName()?.to_string();
                add_label(&mut out, &name);
                if !LABELS.contains(&name.as_str()) {
                    // Some Chromium status regions have an empty accessible name and
                    // expose the exact status as a child. Query only allowlisted names.
                    if let Ok(child) = status.FindFirst(TreeScope_Descendants, &self.labels) {
                        if !child.CurrentIsOffscreen()?.as_bool() {
                            add_label(&mut out, &child.CurrentName()?.to_string());
                        }
                    }
                }
            }
            let buttons = root.FindAll(TreeScope_Descendants, &self.stop)?;
            for i in 0..buttons.Length()?.min(32) {
                let button = buttons.GetElement(i)?;
                if button.CurrentIsEnabled()?.as_bool() && !button.CurrentIsOffscreen()?.as_bool() {
                    out.working += 1;
                }
            }
            Ok(out)
        }
    }
}
