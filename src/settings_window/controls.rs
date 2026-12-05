//! Native setting controls and snapshot synchronization.
use super::*;
impl State {
    pub(super) unsafe fn create(&mut self, h: HWND) -> Result<(), String> {
        self.child(
            h,
            CATEGORY,
            "LISTBOX",
            "",
            WS_TABSTOP | LBS_NOTIFY as u32 | WS_VISIBLE,
        )?;
        self.child(
            h,
            NARROW_CATEGORY,
            "COMBOBOX",
            "",
            WS_TABSTOP | CBS_DROPDOWNLIST as u32 | WS_VSCROLL,
        )?;
        SetWindowSubclass(
            GetDlgItem(h, NARROW_CATEGORY as i32),
            Some(focus_control_proc),
            usize::MAX,
            h as usize,
        );
        for category in CATEGORIES {
            SendMessageW(
                GetDlgItem(h, CATEGORY as i32),
                LB_ADDSTRING,
                0,
                wide(category).as_ptr() as isize,
            );
            SendMessageW(
                GetDlgItem(h, NARROW_CATEGORY as i32),
                CB_ADDSTRING,
                0,
                wide(category).as_ptr() as isize,
            );
        }
        self.child(
            h,
            INTRO,
            "STATIC",
            "Changes apply immediately. Reset restores one setting.",
            WS_VISIBLE | SS_NOPREFIX,
        )?;
        self.child(
            h,
            FOOTER,
            "STATIC",
            "Saved automatically",
            WS_VISIBLE | SS_NOPREFIX,
        )?;
        self.child(
            h,
            SAVE_RETRY,
            "BUTTON",
            "Retry saving",
            WS_TABSTOP | BS_PUSHBUTTON as u32,
        )?;
        self.pane = CreateWindowExW(
            WS_EX_CONTROLPARENT,
            wide("StageManagerPrototype.SettingsContent").as_ptr(),
            null(),
            WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN | WS_VSCROLL,
            0,
            0,
            1,
            1,
            h,
            PANE as HMENU,
            GetModuleHandleW(null()),
            null(),
        );
        if self.pane.is_null() {
            return Err(platform::err("Create Settings content"));
        }
        for key in KEYS {
            let id = key as usize;
            self.child(self.pane, LABEL + id, "STATIC", key.title(), SS_NOPREFIX)?;
            self.child(self.pane, DEFAULT + id, "STATIC", "", SS_NOPREFIX)?;
            let (class, style) = if key.toggle() {
                ("BUTTON", BS_AUTOCHECKBOX as u32)
            } else if !key.choices().is_empty() || key == Key::Monitor {
                ("COMBOBOX", CBS_DROPDOWNLIST as u32 | WS_VSCROLL)
            } else if key.numeric() {
                ("EDIT", ES_AUTOHSCROLL as u32)
            } else {
                ("BUTTON", BS_PUSHBUTTON as u32)
            };
            self.child(
                self.pane,
                INPUT + id,
                class,
                if key.toggle() { "Enabled" } else { "" },
                WS_TABSTOP | style,
            )?;
            self.child(
                self.pane,
                RESET + id,
                "BUTTON",
                "Reset",
                WS_TABSTOP | BS_PUSHBUTTON as u32,
            )?;
            self.child(self.pane, STATUS + id, "STATIC", key.help(), SS_NOPREFIX)?;
            self.child(
                self.pane,
                RETRY + id,
                "BUTTON",
                "Retry",
                WS_TABSTOP | BS_PUSHBUTTON as u32,
            )?;
        }
        for key in KEYS {
            for base in [INPUT, RESET, RETRY] {
                let child = GetDlgItem(self.pane, (base + key as usize) as i32);
                SetWindowSubclass(child, Some(focus_control_proc), key as usize, h as usize);
            }
        }
        self.child(
            self.pane,
            DIAGNOSTICS,
            "BUTTON",
            "Open Diagnostics…",
            WS_TABSTOP | BS_PUSHBUTTON as u32,
        )?;
        self.child(
            self.pane,
            REPAIR,
            "BUTTON",
            "Repair sidebar docking",
            WS_TABSTOP | BS_PUSHBUTTON as u32,
        )?;
        self.child(
            self.pane,
            UPDATES,
            "BUTTON",
            "Check for updates…",
            WS_TABSTOP | BS_PUSHBUTTON as u32,
        )?;
        self.child(
            self.pane,
            EXCLUDED,
            "BUTTON",
            "Excluded apps…",
            WS_TABSTOP | BS_PUSHBUTTON as u32,
        )?;
        for (index, id) in [DIAGNOSTICS, REPAIR, UPDATES, EXCLUDED]
            .into_iter()
            .enumerate()
        {
            SetWindowSubclass(
                GetDlgItem(self.pane, id as i32),
                Some(focus_control_proc),
                KEYS.len() + index,
                h as usize,
            );
        }
        Ok(())
    }
    pub(super) unsafe fn sync_controls(&mut self, h: HWND) {
        self.syncing = true;
        SendMessageW(
            GetDlgItem(h, CATEGORY as i32),
            LB_SETCURSEL,
            self.category,
            0,
        );
        SendMessageW(
            GetDlgItem(h, NARROW_CATEGORY as i32),
            CB_SETCURSEL,
            self.category,
            0,
        );
        let defaults = Values {
            monitor: self.monitors.first().cloned().unwrap_or_default(),
            ..Default::default()
        };
        for key in KEYS {
            let input = GetDlgItem(self.pane, (INPUT + key as usize) as i32);
            let current = key.text(&self.values);
            let standard = key.text(&defaults);
            let standard_label = if key.toggle() {
                if standard == "true" { "On" } else { "Off" }.to_string()
            } else {
                standard.clone()
            };
            let open_combo = (!key.choices().is_empty() || key == Key::Monitor)
                && SendMessageW(input, CB_GETDROPPEDSTATE, 0, 0) != 0;
            if !self.dirty.contains(&key) && !open_combo {
                if key.toggle() {
                    SendMessageW(input, BM_SETCHECK, usize::from(current == "true"), 0);
                    SetWindowTextW(
                        input,
                        wide(if current == "true" { "On" } else { "Off" }).as_ptr(),
                    );
                } else if key == Key::Background {
                    SetWindowTextW(input, wide(&format!("Edit… ({current})")).as_ptr());
                } else if key.numeric() {
                    if GetFocus() != input || platform::title(input) != current {
                        SetWindowTextW(input, wide(&current).as_ptr());
                    }
                } else {
                    let choices: Vec<String> = if key == Key::Monitor {
                        self.monitors.clone()
                    } else {
                        key.choices().iter().map(|s| (*s).into()).collect()
                    };
                    let count = SendMessageW(input, CB_GETCOUNT, 0, 0);
                    let same = count == choices.len() as isize
                        && (0..choices.len()).all(|i| {
                            let mut buf =
                                vec![
                                    0u16;
                                    SendMessageW(input, CB_GETLBTEXTLEN, i, 0).max(0) as usize + 1
                                ];
                            SendMessageW(input, CB_GETLBTEXT, i, buf.as_mut_ptr() as isize);
                            String::from_utf16_lossy(&buf[..buf.len() - 1]) == choices[i]
                        });
                    if !same {
                        SendMessageW(input, CB_RESETCONTENT, 0, 0);
                        for choice in &choices {
                            SendMessageW(input, CB_ADDSTRING, 0, wide(choice).as_ptr() as isize);
                        }
                    }
                    let selected = choices.iter().position(|c| c == &current).unwrap_or(0);
                    SendMessageW(input, CB_SETCURSEL, selected, 0);
                }
            }
            SetWindowTextW(
                GetDlgItem(self.pane, (DEFAULT + key as usize) as i32),
                wide(&format!(
                    "Default: {standard_label}{}",
                    if current != standard {
                        " · Modified"
                    } else {
                        ""
                    }
                ))
                .as_ptr(),
            );
            EnableWindow(
                GetDlgItem(self.pane, (RESET + key as usize) as i32),
                (current != standard || self.dirty.contains(&key)).into(),
            );
            let status = match self.feedback.get(&key) {
                Some(Feedback::Saved) => "Saved",
                Some(Feedback::Error(e) | Feedback::SaveError(e)) => e.as_str(),
                None => key.help(),
            };
            SetWindowTextW(
                GetDlgItem(self.pane, (STATUS + key as usize) as i32),
                wide(status).as_ptr(),
            );
        }
        SetWindowTextW(
            GetDlgItem(h, FOOTER as i32),
            wide(
                self.save_error
                    .as_deref()
                    .unwrap_or("Changes save automatically · No Save button needed"),
            )
            .as_ptr(),
        );
        self.syncing = false;
    }
}
