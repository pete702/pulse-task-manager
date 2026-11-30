//! Bottom action bar and grouped process actions (split from table_menu.rs).
use crate::modules::cpu::model::{ProcessCpuItem, RawProcessCpuRow};
use crate::modules::cpu::table_menu::{action_button, resolve_group_targets, GroupTarget};
pub(crate) use crate::modules::cpu::table_menu_affinity::spawn_affinity;
use crate::modules::cpu::table_state::CpuTableState;
use crate::platform::qos as q;
use crate::theme::colors;
use eframe::egui;
use std::time::Instant;

fn wk(state: &mut CpuTableState) {
    state.last_action_msg = Some(("Working...".to_owned(), Instant::now()));
}
fn ct_ok(t: &GroupTarget) -> bool {
    t.creation_time
        .is_none_or(|ct| crate::modules::memory::query_creation_time_by_pid(t.pid) == Some(ct))
}
pub(crate) fn spawn_trim(state: &mut CpuTableState, targets: Vec<GroupTarget>, name: String) {
    let total = targets.len();
    wk(state);
    state.spawn_menu_action(move || {
        let (mut ok, mut last) = (0, String::new());
        for (idx, t) in targets.into_iter().enumerate() {
            if idx == 0 && !ct_ok(&t) {
                last = "identity mismatch".to_owned();
                continue;
            }
            let _pid = t.pid;
            let _ct = t.creation_time;
            match q::trim_process_working_set(t.pid, &t.name, t.creation_time, t.exe_path) {
                Ok(()) => {
                    if _ct.is_none_or(|c| {
                        crate::modules::memory::query_creation_time_by_pid(_pid) == Some(c)
                    }) {
                        ok += 1;
                    } else {
                        last = "identity mismatch".to_owned();
                    }
                }
                Err(e) => last = e,
            }
        }
        let m = if total == 1 {
            if ok == 1 {
                "Working set trimmed".to_owned()
            } else {
                format!("Trim blocked: {last}")
            }
        } else {
            format!("Trimmed RAM for {ok}/{total} processes in {name} group")
        };
        (m, None, Vec::new())
    });
}
pub(crate) fn spawn_eco(
    state: &mut CpuTableState,
    targets: Vec<GroupTarget>,
    name: String,
    enable: bool,
) {
    let keys: Vec<(u32, u64)> = targets.iter().map(|t| (t.pid, t.start_time)).collect();
    let prevs: Vec<Option<bool>> =
        targets.iter().map(|t| state.eco_overrides.get(&(t.pid, t.start_time)).copied()).collect();
    let total = targets.len();
    let (lead, lst) = (targets[0].pid, targets[0].start_time);
    let pairs: Vec<(GroupTarget, Option<bool>)> = targets.into_iter().zip(prevs).collect();
    wk(state);
    let submitted = state.spawn_menu_action(move || {
        let (mut ok, mut last) = (0, String::new());
        let mut rollbacks: Vec<((u32, u64), Option<bool>)> = Vec::new();
        for (idx, (t, prev)) in pairs.into_iter().enumerate() {
            if idx == 0 && !ct_ok(&t) {
                last = "identity mismatch".to_owned();
                rollbacks.push(((t.pid, t.start_time), prev));
                continue;
            }
            let _pid = t.pid;
            let _ct = t.creation_time;
            match q::set_process_eco_qos(t.pid, &t.name, t.creation_time, t.exe_path, enable) {
                Ok(()) => {
                    if _ct.is_none_or(|c| {
                        crate::modules::memory::query_creation_time_by_pid(_pid) == Some(c)
                    }) {
                        ok += 1;
                    } else {
                        last = "identity mismatch".to_owned();
                        rollbacks.push(((t.pid, t.start_time), prev));
                    }
                }
                Err(e) => {
                    last = e;
                    rollbacks.push(((t.pid, t.start_time), prev));
                }
            }
        }
        let v = if enable { "enabled" } else { "disabled" };
        if total == 1 {
            let m = if ok == 1 { format!("EcoQoS {v}") } else { format!("EcoQoS blocked: {last}") };
            (m, (ok == 1).then_some((lead, lst, enable)), rollbacks)
        } else {
            (format!("EcoQoS {v} for {ok}/{total} processes in {name} group"), None, rollbacks)
        }
    });
    // Optimistic override only after the job really reached the worker.
    if submitted {
        for (pid, st) in keys {
            state.record_eco_override(pid, st, enable);
        }
    }
}
pub(crate) fn spawn_open(state: &mut CpuTableState, targets: Vec<GroupTarget>) {
    let t = targets.into_iter().next().unwrap();
    wk(state);
    state.spawn_menu_action(move || {
        if !ct_ok(&t) {
            return ("Open blocked: identity mismatch".to_owned(), None, Vec::new());
        }
        let m = match q::open_process_file_location(
            t.pid,
            &t.name,
            t.creation_time,
            t.exe_path.as_deref(),
        ) {
            Ok(()) => "Opened file location".to_owned(),
            Err(e) => format!("Open blocked: {e}"),
        };
        (m, None, Vec::new())
    });
}
pub(crate) fn spawn_kill(state: &mut CpuTableState, targets: Vec<GroupTarget>, name: String) {
    let total = targets.len();
    wk(state);
    let submitted = state.spawn_menu_action(move || {
        let (mut ok, mut last) = (0, String::new());
        let mut skipped_protected = 0usize;
        let mut leader_checked = false;
        for t in targets {
            if crate::modules::cpu::kill_modal::is_protected_pid(t.pid) {
                skipped_protected += 1;
                continue;
            }
            if !leader_checked {
                leader_checked = true;
                if !ct_ok(&t) {
                    last = "identity mismatch".to_owned();
                    continue;
                }
            }
            // TerminateProcess success is final: a still-closing handle is not a mismatch.
            match q::terminate_process(t.pid, &t.name, t.creation_time, t.exe_path) {
                Ok(()) => ok += 1,
                Err(e) => last = e,
            }
        }
        let m = if total == 1 {
            crate::modules::cpu::kill_modal::termination_status(ok, total, skipped_protected, &last)
        } else if skipped_protected > 0 && ok == 0 && skipped_protected == total {
            "Skipped protected/self process".to_owned()
        } else if skipped_protected > 0 {
            format!(
                "Terminated {ok}/{total} processes in {name} group (skipped {skipped_protected} protected/self)"
            )
        } else {
            format!("Terminated {ok}/{total} processes in {name} group")
        };
        (m, None, Vec::new())
    });
    // Clear selection/kill state only once the job was actually accepted.
    if submitted {
        state.selected_pid = None;
        state.selected_start_time = None;
        state.selected_name = None;
        state.selected_exe_path = None;
        state.confirm_kill = None;
    }
}
pub(crate) fn render_bottom_action_bar(
    ui: &mut egui::Ui,
    selected: Option<&ProcessCpuItem>,
    raw: &[RawProcessCpuRow],
    state: &mut CpuTableState,
) {
    if state.action_rx.is_none()
        && state.last_action_msg.as_ref().is_some_and(|(_, at)| at.elapsed().as_secs() >= 8)
    {
        state.last_action_msg = None;
    }
    ui.horizontal(|ui| {
        let can_act = selected.is_some();
        if let Some((pid, _, at)) = state.confirm_kill.as_ref() {
            if Instant::now().duration_since(*at).as_secs() >= 3 || state.selected_pid != Some(*pid)
            {
                state.confirm_kill = None;
            }
        }
        if let Some(item) = selected {
            if action_button(ui, can_act, "[ Trim RAM ]", colors::ACCENT_CYAN).clicked() {
                let t = resolve_group_targets(item, state.group_clones, raw);
                spawn_trim(state, t, item.name.to_string());
            }
            if action_button(ui, can_act, "[ EcoQoS ]", crate::theme::OPTIMAL_EMERALD).clicked() {
                let t = resolve_group_targets(item, state.group_clones, raw);
                spawn_eco(state, t, item.name.to_string(), item.eco_qos != Some(true));
            }
            if action_button(ui, can_act, "[ Open Location ]", colors::TEXT_PRIMARY).clicked() {
                let t = resolve_group_targets(item, state.group_clones, raw);
                spawn_open(state, t);
            }
            let path = raw
                .iter()
                .find(|r| r.pid == item.pid && r.start_time == item.start_time)
                .and_then(|r| r.exe_path.as_deref())
                .unwrap_or("");
            let blocked = crate::platform::suspend::is_suspend_blocklisted(
                &item.name,
                path,
                item.pid,
                std::process::id(),
            );
            let suspended = crate::platform::suspend::is_process_suspended(
                item.pid,
                item.creation_time.unwrap_or(0),
            );
            let label = if suspended { "[ Resume ]" } else { "[ Suspend ]" };
            if action_button(ui, can_act && !blocked, label, colors::ACCENT_AMBER).clicked() {
                let t = resolve_group_targets(item, state.group_clones, raw);
                if suspended {
                    crate::modules::cpu::table_menu::spawn_resume(state, t, item.name.to_string());
                } else {
                    crate::modules::cpu::table_menu::spawn_suspend(state, t, item.name.to_string());
                }
            }
            if let Some((armed, _, _)) = state.confirm_kill {
                if armed == item.pid {
                    if action_button(ui, true, "[ Cancel ]", colors::TEXT_SECONDARY).clicked() {
                        state.confirm_kill = None;
                        state.last_action_msg = Some(("Kill cancelled".to_owned(), Instant::now()));
                    }
                    if action_button(ui, true, "[ Confirm Kill (3s) ]", colors::ACCENT_RED)
                        .clicked()
                    {
                        let frozen =
                            state.confirm_kill.take().map(|(_, t, _)| t).unwrap_or_default();
                        spawn_kill(state, frozen, item.name.to_string());
                    }
                } else {
                    state.confirm_kill = None;
                }
            } else if action_button(ui, can_act, "[ End Task ]", colors::ACCENT_RED).clicked() {
                let gc = state.group_clones;
                crate::modules::cpu::table_menu::arm_context_menu_kill(state, item, gc, raw);
                let m =
                    format!("Click Confirm Kill within 3s to end {} (PID {})", item.name, item.pid);
                state.last_action_msg = Some((m, Instant::now()));
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let msg = state.last_action_msg.as_ref().map(|(s, _)| s.as_str()).unwrap_or("");
            let c = if msg.contains("blocked") {
                colors::ACCENT_RED
            } else if msg.is_empty() {
                colors::TEXT_SECONDARY
            } else {
                colors::ACCENT_CYAN
            };
            let rt = egui::RichText::new(if msg.is_empty() { " " } else { msg });
            let rt = rt.monospace().size(10.0).color(c);
            let l = egui::Label::new(rt).truncate(true);
            ui.add_sized(egui::Vec2::new(280.0, 18.0), l);
        });
    });
}
