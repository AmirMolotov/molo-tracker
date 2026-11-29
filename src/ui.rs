use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use chrono::{Datelike, Days, Local, TimeZone};
use rune::tok::motion;
use rune::{
    Color, Cx, El, Key, KeyEvent, ScrollSpec, TextEdit, TextStyle, Transition, Tx, col, el, row,
    text, text_input,
};

use crate::store::{Appearance, Session};
use crate::{GroupEdit, Screen, State};

mod reports;
mod website_settings;

mod palette;
use palette::*;

const BODY: TextStyle = TextStyle::new(14.0, 450.0);
const LABEL: TextStyle = TextStyle::new(11.0, 620.0).mono().tracking(0.7);
const TIME: TextStyle = TextStyle::new(13.0, 500.0).mono();
const TITLE: TextStyle = TextStyle::new(27.0, 560.0).tracking(-0.9);
const SETTINGS_WIDTH: f32 = 920.0;
const SETTINGS_SECTION_INSET: f32 = 12.0;

pub(crate) fn caption_colors(appearance: Appearance) -> Option<(u32, u32)> {
    (appearance == Appearance::Dark).then(|| (appearance.rgb(SURFACE), appearance.rgb(INK)))
}

fn label(value: impl Into<String>, style: TextStyle, color: Color) -> El {
    text(value).font(style).color(color)
}

fn heading(palette: Appearance, value: &str, level: u32) -> El {
    let style = if level == 1 {
        TextStyle::new(38.0, 550.0).tracking(-1.5)
    } else {
        TITLE
    };
    label(value, style, palette.color(INK))
        .role("heading")
        .level(level)
}

fn panel(palette: Appearance) -> El {
    col()
        .min_w(0.0)
        .padding(22.0)
        .gap(14.0)
        .radius(15.0)
        .fill(palette.color(SURFACE))
        .border(1.0, palette.color(LINE))
}

fn button(
    palette: Appearance,
    key: &str,
    name: &str,
    selected: bool,
    disabled: bool,
    f: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let mut node = row()
        .key(key)
        .role("button")
        .label(name)
        .disabled(disabled)
        .focusable(!disabled)
        .focus_ring(2.0, 2.0, palette.color(ACCENT))
        .center()
        .h(44.0)
        .min_w(0.0)
        .px(13.0)
        .radius(9.0)
        .border(
            1.0,
            if selected {
                palette.color(FOREST)
            } else {
                palette.color(LINE)
            },
        )
        .fill(if selected {
            palette.color(FOREST)
        } else {
            palette.color(SURFACE)
        })
        .child(
            label(
                name,
                BODY,
                if selected {
                    palette.color(PAPER)
                } else {
                    palette.color(MUTED)
                },
            )
            .min_w(0.0)
            .truncate()
            .help_when_truncated(name),
        );
    if !disabled {
        node = node
            .hover(if selected {
                palette.color(FOREST_HOVER)
            } else {
                palette.color(BUTTON_HOVER)
            })
            .motion(motion::SNAPPY)
            .on_press_tx(f);
    } else {
        node = node.opacity(0.55);
    }
    node
}

fn separator(palette: Appearance) -> El {
    el().w_full().h(1.0).fill(palette.color(LINE))
}

fn search_field(
    palette: Appearance,
    key: &str,
    hint: &str,
    edit: &TextEdit,
    access: fn(&mut State) -> &mut TextEdit,
) -> El {
    let accent = palette.color(ACCENT);
    let field = key.to_owned();
    let searching = !edit.text.is_empty();
    let style = if searching {
        TextStyle::new(38.0, 620.0).tracking(-1.0)
    } else {
        BODY
    };
    let mut bar = row()
        .w_full()
        .min_w(0.0)
        .h(if searching { 68.0 } else { 44.0 })
        .radius(7.0)
        .center_y()
        .gap(10.0)
        .fill(palette.color(BASE))
        .border(1.0, palette.color(INPUT_LINE))
        .focus_within_ring(2.0, 1.0, accent)
        .child(
            el().size(34.0, 34.0)
                .ml(4.0)
                .radius(4.0)
                .fill(palette.color(SELECTED))
                .center()
                .child(
                    el().size(17.0, 17.0).a11y_hidden().shape(
                        rune::Shape::new()
                            .stroke(
                                (0..=24)
                                    .map(|i| {
                                        let angle = std::f32::consts::TAU * i as f32 / 24.0;
                                        [7.0 + 4.4 * angle.cos(), 7.0 + 4.4 * angle.sin()]
                                    })
                                    .collect::<Vec<_>>(),
                                1.6,
                                accent,
                            )
                            .line(
                                [10.4, 10.4],
                                [15.0, 15.0],
                                1.6,
                                rune::LineCap::Round,
                                accent,
                            )
                            .view_box(17.0, 17.0),
                    ),
                ),
        )
        .child(
            text_input(edit, style)
                .key(key)
                .label(hint)
                .single_line()
                .min_w(0.0)
                .grow(1.0)
                .color(palette.color(INK))
                .placeholder(hint, palette.color(MUTED))
                .caret(accent, palette.color(HIGHLIGHT))
                .on_edit(access)
                .on_input_key(move |s, event, _| {
                    if event.key == Key::Escape && !access(s).text.is_empty() {
                        *access(s) = TextEdit::new("");
                        return true;
                    }
                    false
                }),
        );
    if searching {
        bar = bar.child(
            row()
                .key(format!("{key}-clear"))
                .size(44.0, 44.0)
                .center()
                .role("button")
                .label("Clear search")
                .help("Clear search (Esc)")
                .focusable(true)
                .focus_ring(2.0, -3.0, accent)
                .radius(6.0)
                .hover(palette.color(SELECTED))
                .on_press_tx(move |s: &mut State, tx| {
                    *access(s) = TextEdit::new("");
                    tx.focus(&field, true);
                })
                .child(label("×", TextStyle::new(19.0, 500.0), accent)),
        );
    } else {
        bar = bar.child(el().w(11.0));
    }
    bar
}

fn search_query(edit: &TextEdit) -> String {
    edit.text.trim().to_lowercase()
}

pub fn search_key(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    let (field, edit) = match s.screen {
        Screen::Activity => ("chart-search", &mut s.chart_search),
        Screen::Settings if s.idle_exceptions_open => {
            ("idle-exception-search", &mut s.idle_exception_search)
        }
        Screen::Settings if s.settings_websites => {
            ("settings-website-search", &mut s.website_search)
        }
        Screen::Settings => ("folder-search", &mut s.folder_search),
        Screen::Reports if s.report_websites => {
            ("report-website-search", &mut s.report_website_search)
        }
        Screen::Reports => ("report-app-search", &mut s.report_app_search),
        Screen::Calendar => return false,
    };
    if event.is_command('f') {
        let field = tx
            .focused()
            .filter(|key| key.ends_with("-search"))
            .unwrap_or(field)
            .to_owned();
        tx.scroll_center_in("page", &field);
        tx.focus(field, true);
        return true;
    }
    if tx
        .focused()
        .is_some_and(|key| key.ends_with("-input") || key.ends_with("-search"))
        || event.is_command_chord()
    {
        return false;
    }
    if let Key::Text(value) = &event.key
        && !value.trim().is_empty()
        && !value.chars().any(char::is_control)
    {
        *edit = TextEdit::new("");
        edit.insert(value);
        tx.scroll_center_in("page", field);
        tx.focus(field, true);
        return true;
    }
    false
}

fn empty_message(palette: Appearance, message: &str) -> El {
    label(message, BODY, palette.color(MUTED)).wrap()
}

fn app_color(palette: Appearance, key: &str) -> Color {
    let colors = [
        Swatch(0x315f49, 0x76ad8b),
        Swatch(0x606f32, 0xabba72),
        Swatch(0x3f7078, 0x72b7c3),
        Swatch(0x926344, 0xd89262),
        Swatch(0x73594d, 0xc8988b),
        Swatch(0x546b52, 0x92c38a),
    ];
    let mut hash = DefaultHasher::new();
    key.hash(&mut hash);
    palette.color(colors[hash.finish() as usize % colors.len()])
}

fn app_mark(palette: Appearance, state: &State, key: &str) -> El {
    let mark = el().size(18.0, 18.0).center();
    if let Some(icon) = state.icon(key)
        && icon.size().is_some()
    {
        return mark.pixels(icon.pixels());
    }
    mark.child(
        el().size(8.0, 8.0)
            .radius(4.0)
            .fill(app_color(palette, key)),
    )
}

fn duration(ms: i64) -> String {
    let sec = ms / 1000;
    match sec {
        0 if ms > 0 => "<1s".into(),
        0..60 => format!("{sec}s"),
        60..3600 => format!("{}m {:02}s", sec / 60, sec % 60),
        _ => format!("{}h {:02}m", sec / 3600, sec / 60 % 60),
    }
}

fn time(ms: i64) -> String {
    Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|value| value.format("%H:%M:%S").to_string())
        .unwrap_or_else(|| "—".into())
}

fn activity(palette: Appearance, s: &State, compact: bool) -> El {
    let mut by_app = BTreeMap::new();
    for part in crate::store::covered(&s.sessions) {
        let session = part.session;
        let total = by_app
            .entry(session.app.id.key.as_str())
            .or_insert((&session.app, 0));
        total.1 += part.end - part.start;
    }
    let mut apps: Vec<_> = by_app.into_iter().collect();
    apps.sort_by(|a, b| {
        b.1.1
            .cmp(&a.1.1)
            .then_with(|| a.1.0.label().cmp(b.1.0.label()))
    });
    let total = apps.iter().map(|(_, (_, ms))| ms).sum();
    let maximum = apps.first().map_or(1, |(_, (_, ms))| *ms);

    let date = s.day.format("%A, %b %-d, %Y").to_string();
    let date_controls = row()
        .gap(6.0)
        .center_y()
        .child(button(
            palette,
            "previous",
            "Previous",
            false,
            s.day <= s.first,
            |s, _| {
                if let Some(day) = s.day.checked_sub_days(Days::new(1)) {
                    s.select_day(day);
                }
            },
        ))
        .child(button(
            palette,
            "today",
            "Today",
            s.day == s.today,
            s.day == s.today,
            |s, _| {
                s.select_day(s.today);
            },
        ))
        .child(button(
            palette,
            "next",
            "Next",
            false,
            s.day >= s.today,
            |s, _| {
                if let Some(day) = s.day.checked_add_days(Days::new(1)) {
                    s.select_day(day);
                }
            },
        ));
    let day_row = if compact {
        col().gap(8.0)
    } else {
        row().center_y().gap(12.0)
    };
    let day_row = day_row
        .child(
            col()
                .min_w(0.0)
                .grow(1.0)
                .child(heading(palette, "Activity", 1))
                .child(label(date, BODY, palette.color(MUTED)).wrap()),
        )
        .child(date_controls);

    let focus = col()
        .key("focus-summary")
        .min_w(0.0)
        .grow(1.0)
        .padding(24.0)
        .gap(13.0)
        .radius(15.0)
        .fill(palette.color(FOREST))
        .child(label("FOCUS TIME", LABEL, palette.color(PALE)))
        .child(label(
            duration(total),
            TextStyle::new(if compact { 48.0 } else { 55.0 }, 530.0).tracking(-3.0),
            palette.color(LIME),
        ))
        .child(label(
            format!("{} apps  /  {} sessions", apps.len(), s.sessions.len()),
            BODY,
            palette.color(PAPER),
        ))
        .child(el().min_h(12.0).grow(1.0))
        .child(el().w_full().h(1.0).fill(palette.color(FEATURE_LINE)))
        .child(
            label(
                comparison(total, s.prior_total, s.day == s.today),
                BODY,
                palette.color(PALE),
            )
            .wrap(),
        );

    let query = search_query(&s.chart_search);
    let matched = apps.into_iter().filter(|(_, (app, _))| app.matches(&query));
    let has_match = matched.clone().next().is_some();
    let mut bars = col().key("bar-list").w_full().gap(11.0);
    for (key, (app, ms)) in matched {
        let ratio = (ms as f64 / maximum as f64) as f32;
        bars = bars.child(
            col()
                .key(format!("bar:{key}"))
                .w_full()
                .gap(5.0)
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .center_y()
                        .child(app_mark(palette, s, key))
                        .child(
                            label(app.label(), BODY, palette.color(INK))
                                .min_w(0.0)
                                .grow(1.0)
                                .truncate(),
                        )
                        .child(label(duration(ms), TIME, palette.color(MUTED))),
                )
                .child(
                    el().w_full()
                        .h(6.0)
                        .radius(3.0)
                        .fill(palette.color(BASE))
                        .child(
                            el().key("value")
                                .w_frac(ratio)
                                .h(6.0)
                                .radius(3.0)
                                .fill(app_color(palette, key))
                                .motion(motion::SNAPPY),
                        ),
                ),
        );
    }
    let chart = panel(palette)
        .key("usage-chart")
        .grow(1.45)
        .child(heading(palette, "Usage by app", 2))
        .child(search_field(
            palette,
            "chart-search",
            "Search apps",
            &s.chart_search,
            |s| &mut s.chart_search,
        ))
        .child(if s.sessions.is_empty() {
            col().h(118.0).gap(12.0).child(separator(palette)).child(
                label(
                    "App totals will appear here after a focus session.",
                    BODY,
                    palette.color(MUTED),
                )
                .wrap(),
            )
        } else if !has_match {
            col()
                .h(118.0)
                .child(empty_message(palette, "No matching apps."))
        } else {
            col()
                .key("chart-scroll")
                .w_full()
                .h(168.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(bars)
        });
    let overview = if compact {
        col().w_full()
    } else {
        row().w_full()
    };
    let overview = overview.gap(14.0).child(focus).child(chart);

    col()
        .key("activity-content")
        .w_full()
        .gap(16.0)
        .child(day_row)
        .child(overview)
        .child(timetable(palette, s, compact))
}

fn aliases_and_groups(palette: Appearance, s: &State, compact: bool, cx: &Cx<State>) -> El {
    let tabs = row()
        .gap(6.0)
        .role("group")
        .label("Group settings")
        .child(
            button(
                palette,
                "manage-apps",
                "Apps",
                !s.settings_websites,
                false,
                |s, _| {
                    s.settings_websites = false;
                    s.drag_preview = None;
                },
            )
            .checked(!s.settings_websites),
        )
        .child(
            button(
                palette,
                "manage-websites",
                "Websites",
                s.settings_websites,
                false,
                |s, _| {
                    s.settings_websites = true;
                    s.drag_preview = None;
                    s.refresh_websites();
                },
            )
            .checked(s.settings_websites),
        );
    col()
        .key("aliases-content")
        .w_full()
        .gap(12.0)
        .child(heading(palette, "App aliases and groups", 2))
        .child(tabs)
        .child(if s.settings_websites {
            website_settings::view(palette, s, compact, cx)
        } else {
            aliases(palette, s, compact, cx)
        })
}

fn aliases(palette: Appearance, s: &State, compact: bool, cx: &Cx<State>) -> El {
    let targets = GroupDropTargets::new(s, cx);
    let mut entries = col().key("app-rows").w_full().gap(3.0);
    for app in s.visible_apps() {
        let key = app.id.key.clone();
        let drag = group_drag(key.clone(), targets.clone());
        let selected = s.selection.contains(&key);
        let lifted = selected && s.drag_preview.is_some();
        let name = app.label().to_owned();
        let group = app.group.as_ref().filter(|_| s.folder.is_none());
        entries = entries.child(
            row()
                .key(format!("app:{key}"))
                .role("button")
                .label(&name)
                .focusable(true)
                .focus_ring(2.0, 2.0, palette.color(ACCENT))
                .min_h(44.0)
                .px(10.0)
                .gap(9.0)
                .center_y()
                .radius(8.0)
                .fill(palette.color(if selected { SELECTED } else { SURFACE }))
                .hover(palette.color(if selected { SELECTED_HOVER } else { BASE }))
                .motion(motion::SNAPPY)
                .offset(0.0, if lifted { -2.0 } else { 0.0 })
                .opacity(if lifted { 0.56 } else { 1.0 })
                .child(app_mark(palette, s, &key))
                .on_press_tx(move |s: &mut State, tx| {
                    let mods = tx.mods();
                    s.select(&key, mods.ctrl, mods.shift);
                })
                .on_drag(drag)
                .child(
                    label(name, BODY, palette.color(INK))
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .children(group.map(|name| {
                    label(name, LABEL, palette.color(MUTED))
                        .max_w(110.0)
                        .truncate()
                })),
        );
    }
    if s.visible_apps().next().is_none() {
        entries = entries.child(empty_message(
            palette,
            if search_query(&s.folder_search).is_empty() {
                "No apps in this group."
            } else {
                "No matching apps in this group."
            },
        ));
    }
    let list = panel(palette).key("app-list").grow(1.0)
        .child(label("Ctrl-click to toggle apps or Shift-click to select a range. Drop selected apps on a group.", BODY, palette.color(MUTED)).wrap())
        .child(group_folders(palette, s))
        .children(s.folder.as_ref().and_then(|key| s.folders.get(key)).map(|name| folder_editor(palette, s, name)))
        .children(s.folder_notice.as_ref().map(|message| label(message, BODY, palette.color(ACCENT)).wrap()))
        .child(search_field(palette, "folder-search", "Search apps in this group", &s.folder_search, |s| &mut s.folder_search))
        .child(col().key("folder-apps").w_full().h(if compact { 210.0 } else { 298.0 })
            .scroll(ScrollSpec { stick_bottom: false }).child(entries));

    let mut editor =
        panel(palette)
            .key("alias-editor")
            .grow(1.0)
            .child(heading(palette, "App settings", 2));
    if let Some(app) = &s.selected {
        editor = editor
            .child(label(&app.name, BODY, palette.color(MUTED)).wrap())
            .child(label("ALIAS", LABEL, palette.color(MUTED)))
            .child(
                el().w_full()
                    .h(44.0)
                    .px(10.0)
                    .center_y()
                    .radius(8.0)
                    .border(1.0, palette.color(LINE))
                    .fill(palette.color(BASE))
                    .child(
                        text_input(&s.alias, BODY)
                            .key("alias-input")
                            .label("Application alias")
                            .color(palette.color(INK))
                            .caret(palette.color(ACCENT), palette.color(HIGHLIGHT))
                            .w_full()
                            .on_edit(|s: &mut State| &mut s.alias)
                            .on_submit(|s: &mut State, _| s.save_alias()),
                    ),
            )
            .child(button(
                palette,
                "save-alias",
                "Save alias",
                true,
                false,
                |s, _| s.save_alias(),
            ))
            .child(separator(palette));
    } else if !s.selection.is_empty() {
        editor = editor.child(label(
            format!("{} selected", crate::app_count(s.selection.len())),
            BODY,
            palette.color(MUTED),
        ));
    }
    let hidden = s.selection.len()
        - s.visible_apps()
            .filter(|app| s.selection.contains(&app.id.key))
            .count();
    if hidden > 0 {
        editor = editor.child(
            label(
                format!("{} selected outside this search", crate::app_count(hidden)),
                BODY,
                palette.color(MUTED),
            )
            .wrap(),
        );
    }
    let action = if s.selection.is_empty() {
        "Create group"
    } else {
        "Move to group"
    };
    editor = editor
        .child(label("GROUP NAME", LABEL, palette.color(MUTED)))
        .child(
            el().w_full()
                .h(44.0)
                .px(10.0)
                .center_y()
                .radius(8.0)
                .border(1.0, palette.color(LINE))
                .fill(palette.color(BASE))
                .child(
                    text_input(&s.group_input, BODY)
                        .key("group-input")
                        .label("Group name")
                        .color(palette.color(INK))
                        .caret(palette.color(ACCENT), palette.color(HIGHLIGHT))
                        .w_full()
                        .on_edit(|s: &mut State| &mut s.group_input)
                        .on_submit(|s: &mut State, _| s.save_group()),
                ),
        )
        .child(button(
            palette,
            "save-group",
            action,
            true,
            false,
            |s, _| s.save_group(),
        ));
    if let Some(message) = &s.notice {
        editor = editor.child(label(message, BODY, palette.color(ACCENT)).wrap());
    }
    let split = if compact { col() } else { row().items_start() };
    split.w_full().gap(14.0).child(list).child(editor)
}

fn folder_editor(palette: Appearance, s: &State, folder: &str) -> El {
    let name = folder.to_owned();
    let bar = row().center_y().gap(8.0).child(
        label(folder, TextStyle::new(16.0, 650.0), palette.color(INK))
            .grow(1.0)
            .min_w(0.0)
            .truncate()
            .help_when_truncated(folder),
    );
    let editor = col()
        .key("folder-editor")
        .gap(10.0)
        .child(separator(palette));
    let editor = match s.group_edit {
        None => editor.child(
            bar.child(group_action(
                palette,
                "rename-folder",
                "Rename",
                "Rename group",
                false,
                false,
                move |s, tx| {
                    s.group_edit = Some(GroupEdit::Rename);
                    s.folder_name = TextEdit::new(&name);
                    s.folder_notice = None;
                    tx.focus("folder-name-input", true);
                },
            ))
            .child(group_action(
                palette,
                "delete-folder",
                "Delete",
                "Delete group",
                true,
                false,
                |s, tx| {
                    s.group_edit = Some(GroupEdit::Delete);
                    s.folder_notice = None;
                    tx.focus("cancel-folder-delete", true);
                },
            )),
        ),
        Some(GroupEdit::Rename) => editor.child(bar).child(
            col()
                .gap(8.0)
                .child(
                    el().w_full()
                        .h(44.0)
                        .px(10.0)
                        .center_y()
                        .radius(8.0)
                        .border(1.0, palette.color(LINE))
                        .fill(palette.color(BASE))
                        .focus_within_ring(2.0, 1.0, palette.color(ACCENT))
                        .child(
                            text_input(&s.folder_name, BODY)
                                .key("folder-name-input")
                                .label("New name for the selected group")
                                .single_line()
                                .color(palette.color(INK))
                                .caret(palette.color(ACCENT), palette.color(HIGHLIGHT))
                                .w_full()
                                .on_edit(|s: &mut State| &mut s.folder_name)
                                .on_submit(save_group_name),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .justify_end()
                        .gap(8.0)
                        .flex_wrap()
                        .child(button(
                            palette,
                            "cancel-folder-rename",
                            "Cancel",
                            false,
                            false,
                            |s, tx| {
                                s.group_edit = None;
                                s.folder_notice = None;
                                tx.focus("rename-folder", true);
                            },
                        ))
                        .child(button(
                            palette,
                            "save-folder-name",
                            "Save name",
                            true,
                            s.folder_name.text.trim() == folder,
                            save_group_name,
                        )),
                ),
        ),
        Some(GroupEdit::Delete) => editor.child(bar).child(
            col()
                .gap(8.0)
                .child(
                    label(
                        "Its apps will move to Ungrouped. Their activity history will be kept.",
                        BODY,
                        palette.color(MUTED),
                    )
                    .wrap(),
                )
                .child(
                    row()
                        .w_full()
                        .justify_end()
                        .gap(8.0)
                        .flex_wrap()
                        .child(button(
                            palette,
                            "cancel-folder-delete",
                            "Cancel",
                            false,
                            false,
                            |s, tx| {
                                s.group_edit = None;
                                s.folder_notice = None;
                                tx.focus("delete-folder", true);
                            },
                        ))
                        .child(group_action(
                            palette,
                            "confirm-folder-delete",
                            "Delete group",
                            "Confirm group deletion",
                            true,
                            true,
                            |s, tx| {
                                s.change_folder(true);
                                if s.group_edit.is_none() {
                                    tx.focus("folder-all", true);
                                }
                            },
                        )),
                ),
        ),
    };
    editor.child(separator(palette))
}

fn save_group_name(s: &mut State, tx: &mut Tx) {
    s.change_folder(false);
    if s.group_edit.is_none() {
        tx.focus("rename-folder", true);
    }
}

fn group_action(
    palette: Appearance,
    key: &str,
    title: &str,
    accessible_name: &str,
    delete: bool,
    confirm: bool,
    on_press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let (ink, fill, border, hover) = if confirm {
        (WHITE, DANGER_ACTIVE, DANGER_ACTIVE, DANGER_ACTIVE_HOVER)
    } else if delete {
        (DANGER_INK, DANGER_BASE, DANGER_LINE, DANGER_HOVER)
    } else {
        (ACCENT, BASE, LINE, SELECTED)
    };
    let ink = palette.color(ink);
    let shape = if delete {
        rune::Shape::new()
            .stroke(vec![[3.0, 5.0], [15.0, 5.0]], 1.5, ink)
            .stroke(
                vec![[5.0, 5.0], [6.0, 15.0], [12.0, 15.0], [13.0, 5.0]],
                1.5,
                ink,
            )
            .stroke(
                vec![[7.0, 5.0], [7.0, 3.0], [11.0, 3.0], [11.0, 5.0]],
                1.5,
                ink,
            )
    } else {
        rune::Shape::new()
            .stroke(
                vec![
                    [3.0, 15.0],
                    [4.0, 11.0],
                    [12.0, 3.0],
                    [15.0, 6.0],
                    [7.0, 14.0],
                    [3.0, 15.0],
                ],
                1.5,
                ink,
            )
            .stroke(vec![[10.0, 5.0], [13.0, 8.0]], 1.5, ink)
    };
    row()
        .key(key)
        .role("button")
        .label(accessible_name)
        .focusable(true)
        .focus_ring(
            2.0,
            2.0,
            palette.color(if delete { DANGER_INK } else { ACCENT }),
        )
        .center()
        .gap(6.0)
        .h(44.0)
        .min_w(88.0)
        .px(10.0)
        .radius(8.0)
        .fill(palette.color(fill))
        .border(1.0, palette.color(border))
        .hover(palette.color(hover))
        .motion(motion::SNAPPY)
        .on_press_tx(on_press)
        .child(
            el().size(18.0, 18.0)
                .a11y_hidden()
                .shape(shape.view_box(18.0, 18.0)),
        )
        .child(label(title, BODY, ink))
}

fn contains([x, y, w, h]: [f32; 4], [px, py]: [f32; 2]) -> bool {
    px >= x && px < x + w && py >= y && py < y + h
}

#[derive(Clone)]
struct GroupDropTargets {
    page: Option<[f32; 4]>,
    folders: std::rc::Rc<Vec<(String, [f32; 4])>>,
}

impl GroupDropTargets {
    fn new(s: &State, cx: &Cx<State>) -> Self {
        let folders = std::iter::once("")
            .chain(s.folders.keys().map(String::as_str))
            .filter_map(|key| {
                cx.window_layout(&format!("folder:{key}"))
                    .map(|rect| (key.to_owned(), rect))
            })
            .collect();
        Self {
            page: cx.window_layout("page"),
            folders: std::rc::Rc::new(folders),
        }
    }

    fn at(&self, point: [f32; 2]) -> Option<&str> {
        self.page.filter(|rect| contains(*rect, point))?;
        self.folders
            .iter()
            .find(|(_, rect)| contains(*rect, point))
            .map(|(key, _)| key.as_str())
    }
}

fn group_drag(
    source: String,
    targets: GroupDropTargets,
) -> impl Fn(&mut State, &mut rune::Drag, &mut Tx) {
    move |s, drag, tx| match drag.phase {
        rune::Phase::Down => drag.data = 0.0,
        rune::Phase::Move if drag.dx.hypot(drag.dy) >= 6.0 || drag.data != 0.0 => {
            if drag.data == 0.0 {
                drag.data = 1.0;
                if s.settings_websites {
                    s.select_website(&source);
                } else if !s.selection.contains(&source) {
                    s.select(&source, false, false);
                }
                tx.animated();
            }
            let point = drag.window_point();
            s.drag_preview = Some(crate::DragPreview {
                source: source.clone(),
                point,
                target: targets.at(point).map(str::to_owned),
            });
        }
        rune::Phase::Up => {
            if s.drag_preview.take().is_some() {
                tx.animated();
            }
            if drag.data != 0.0
                && !drag.cancelled()
                && let Some(key) = targets.at(drag.window_point())
            {
                let name = s.folders.get(key).cloned().unwrap_or_default();
                if s.settings_websites {
                    s.update_website_group(Some(&name));
                } else {
                    s.move_to_group(&name);
                }
            }
        }
        _ => {}
    }
}

fn open_group_filter(s: &mut State, tx: &mut Tx, key: Option<String>) {
    if s.settings_websites {
        s.website_folder = key;
        s.website_group_domain = None;
        s.website_notice = None;
        tx.scroll_to_instant("settings-website-list", 0.0, 0.0);
    } else {
        s.open_folder(key);
        tx.scroll_to_instant("folder-apps", 0.0, 0.0);
    }
}

fn group_folders(palette: Appearance, s: &State) -> El {
    let (all, filter) = if s.settings_websites {
        ("All websites", &s.website_folder)
    } else {
        ("All apps", &s.folder)
    };
    row()
        .key("app-folders")
        .gap(6.0)
        .flex_wrap()
        .child(button(
            palette,
            "folder-all",
            all,
            filter.is_none(),
            false,
            |s, tx| {
                open_group_filter(s, tx, None);
            },
        ))
        .child(folder_button(palette, s, "", "Ungrouped"))
        .children(
            s.folders
                .iter()
                .map(|(key, name)| folder_button(palette, s, key, name)),
        )
}

fn folder_button(palette: Appearance, s: &State, key: &str, name: &str) -> El {
    let filter = if s.settings_websites {
        &s.website_folder
    } else {
        &s.folder
    };
    let selected = filter.as_deref() == Some(key);
    let over = s
        .drag_preview
        .as_ref()
        .and_then(|drag| drag.target.as_deref())
        == Some(key);
    let key = key.to_owned();
    let ink = palette.color(if selected { PAPER } else { ACCENT });
    row()
        .key(format!("folder:{key}"))
        .role("button")
        .label(name)
        .focusable(true)
        .focus_ring(2.0, 2.0, palette.color(ACCENT))
        .h(44.0)
        .max_w(230.0)
        .min_w(0.0)
        .px(10.0)
        .center_y()
        .gap(7.0)
        .radius(8.0)
        .fill(palette.color(if over {
            HIGHLIGHT
        } else if selected {
            FOREST
        } else {
            BASE
        }))
        .hover(palette.color(if selected { FOREST_HOVER } else { SELECTED }))
        .on_press_tx(move |s: &mut State, tx| {
            open_group_filter(s, tx, Some(key.clone()));
        })
        .child(
            col()
                .size(15.0, 12.0)
                .child(el().w(6.0).h(3.0).radius(1.0).fill(ink))
                .child(el().w(15.0).h(9.0).radius(2.0).fill(ink)),
        )
        .child(
            label(name, BODY, ink)
                .min_w(0.0)
                .truncate()
                .help_when_truncated(name),
        )
}

fn drag_ghost(palette: Appearance, s: &State, viewport: [f32; 2]) -> Option<El> {
    let drag = s.drag_preview.as_ref()?;
    let (name, count) = if s.settings_websites {
        (drag.source.as_str(), 1)
    } else {
        let app = s.apps.iter().find(|app| app.id.key == drag.source)?;
        (app.label(), s.selection.len())
    };
    let [width, height] = viewport;
    let card_width = 224.0;
    let card_height = 46.0;
    let [x, y] = drag.point;
    let left = if x + card_width + 22.0 > width {
        x - card_width - 16.0
    } else {
        x + 16.0
    };
    let top = if y + card_height + 22.0 > height {
        y - card_height - 16.0
    } else {
        y + 16.0
    };

    Some(
        row()
            .key("app-drag-ghost")
            .absolute(
                left.clamp(4.0, (width - card_width - 4.0).max(4.0)),
                top.clamp(4.0, (height - card_height - 4.0).max(4.0)),
            )
            .size(card_width, card_height)
            .px(11.0)
            .gap(8.0)
            .center_y()
            .radius(10.0)
            .fill(palette.color(FOREST))
            .border(
                1.0,
                palette.color(if drag.target.is_some() {
                    LIME
                } else {
                    DRAG_LINE
                }),
            )
            .shadow(6.0, 14.0, palette.color(INK).alpha(0.28))
            .inert()
            .a11y_hidden()
            .children((!s.settings_websites).then(|| app_mark(palette, s, &drag.source)))
            .child(
                label(name, BODY, palette.color(PAPER))
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate(),
            )
            .children(
                (count > 1).then(|| label(crate::app_count(count), LABEL, palette.color(LIME))),
            ),
    )
}

fn checkbox_row(palette: Appearance, key: impl Into<String>, name: &str, checked: bool) -> El {
    let mut checkbox = el()
        .size(18.0, 18.0)
        .radius(4.0)
        .border(1.0, palette.color(if checked { ACCENT } else { MUTED }))
        .fill(palette.color(if checked { FOREST } else { SURFACE }));
    if checked {
        checkbox = checkbox.shape(
            rune::Shape::new()
                .stroke(
                    vec![[4.0, 9.0], [7.5, 12.5], [14.0, 5.5]],
                    1.8,
                    palette.color(LIME),
                )
                .view_box(18.0, 18.0),
        );
    }
    row()
        .key(key)
        .role("checkbox")
        .label(name)
        .checked(checked)
        .focusable(true)
        .focus_ring(2.0, -2.0, palette.color(ACCENT))
        .min_h(44.0)
        .px(9.0)
        .gap(9.0)
        .center_y()
        .radius(8.0)
        .fill(palette.color(if checked { SELECTED } else { SURFACE }))
        .hover(palette.color(BASE))
        .child(checkbox)
        .child(
            label(name, BODY, palette.color(INK))
                .min_w(0.0)
                .truncate()
                .help_when_truncated(name),
        )
}

fn idle_exception_picker(palette: Appearance, s: &State) -> El {
    let query = search_query(&s.idle_exception_search);
    let mut matches = s.apps.iter().filter(|app| app.matches(&query)).peekable();
    let mut picker = col()
        .key("idle-exception-picker")
        .gap(10.0)
        .child(empty_message(
            palette,
            "Checked apps keep recording while they’re in the foreground, even when you’re idle.",
        ))
        .child(search_field(
            palette,
            "idle-exception-search",
            "Find an app",
            &s.idle_exception_search,
            |s| &mut s.idle_exception_search,
        ));
    if matches.peek().is_none() {
        return picker.child(empty_message(
            palette,
            if s.apps.is_empty() {
                "Open an app to see it here."
            } else {
                "No matching apps."
            },
        ));
    }
    let mut choices = col().gap(3.0);
    for app in matches {
        let id = app.id.clone();
        let enabled = s.idle_exceptions.contains(&id.key);
        choices = choices.child(
            checkbox_row(
                palette,
                format!("idle-exception:{}", id.key),
                app.label(),
                enabled,
            )
            .on_press(move |s: &mut State| s.toggle_idle_exception(&id)),
        );
    }
    picker = picker.child(
        col()
            .key("idle-exception-list")
            .max_h(223.0)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(choices),
    );
    picker
}

fn settings(palette: Appearance, s: &State, compact: bool, cx: &Cx<State>) -> El {
    let idle_input = el()
        .w(95.0)
        .h(44.0)
        .px(10.0)
        .center_y()
        .radius(8.0)
        .border(1.0, palette.color(LINE))
        .fill(palette.color(BASE))
        .child(
            text_input(&s.idle_input, BODY)
                .key("idle-input")
                .label("Idle timeout in seconds")
                .single_line()
                .color(palette.color(INK))
                .caret(palette.color(ACCENT), palette.color(HIGHLIGHT))
                .w_full()
                .on_edit(|s: &mut State| &mut s.idle_input)
                .on_submit(|s: &mut State, _| s.save_idle()),
        );
    let mut idle = panel(palette).key("idle-settings")
        .child(heading(palette, "Idle detection", 2))
        .child(label("Pause tracking after this long without mouse or keyboard input. Enter 0 to disable idle detection.", BODY, palette.color(MUTED)).wrap())
        .child(row().center_y().gap(8.0).flex_wrap()
            .child(idle_input).child(label("seconds", BODY, palette.color(MUTED)))
            .child(button(palette, "save-idle", "Save", true, false, |s, _| s.save_idle())));
    if let Some(message) = &s.idle_notice {
        idle = idle.child(label(message, BODY, palette.color(ACCENT)).wrap());
    }
    let exceptions = format!("App exceptions ({})", s.idle_exceptions.len());
    idle = idle.child(separator(palette)).child(
        row().child(
            button(
                palette,
                "idle-exceptions",
                &exceptions,
                false,
                false,
                |s, tx| {
                    s.idle_exceptions_open = !s.idle_exceptions_open;
                    if s.idle_exceptions_open {
                        tx.focus("idle-exception-search", true);
                    }
                },
            )
            .expanded(s.idle_exceptions_open),
        ),
    );
    if s.idle_exceptions_open {
        idle = idle.child(idle_exception_picker(palette, s));
    }
    if let Some(message) = &s.idle_exception_error {
        idle = idle.child(empty_message(palette, message));
    }
    let input = el()
        .w(95.0)
        .h(44.0)
        .px(10.0)
        .center_y()
        .radius(8.0)
        .border(1.0, palette.color(LINE))
        .fill(palette.color(BASE))
        .child(
            text_input(&s.cutoff_input, BODY)
                .key("cutoff-input")
                .label("Cutoff in seconds")
                .color(palette.color(INK))
                .caret(palette.color(ACCENT), palette.color(HIGHLIGHT))
                .w_full()
                .on_edit(|s: &mut State| &mut s.cutoff_input)
                .on_submit(|s: &mut State, _| s.save_cutoff()),
        );
    let mut cutoff = panel(palette).key("cutoff")
        .child(heading(palette, "Timetable cutoff", 2))
        .child(label("Show sessions that meet this minimum. Shorter sessions still count in totals. Enter 0 to show every session.", BODY, palette.color(MUTED)).wrap())
        .child(row().center_y().gap(8.0)
            .child(input).child(label("seconds", BODY, palette.color(MUTED)))
            .child(button(palette, "save-cutoff", "Save", true, false, |s, _| s.save_cutoff())));
    if let Some(message) = &s.cutoff_notice {
        cutoff = cutoff.child(label(message, BODY, palette.color(ACCENT)).wrap());
    }
    // Leave enough scrolling room for the last section to reach the same starting line.
    let last_section_height = cx.layout_size("page").map_or(0.0, |[_, height]| {
        (height - SETTINGS_SECTION_INSET - 20.0).max(0.0)
    });
    row().w_full().justify_center().child(
        col()
            .key("settings-content")
            .w_full()
            .max_w(SETTINGS_WIDTH)
            .gap(16.0)
            .child(heading(palette, "Settings", 1))
            .child(
                panel(palette)
                    .key("appearance-settings")
                    .child(heading(palette, "Appearance", 2))
                    .child(
                        row().gap(6.0).role("group").label("Appearance").children(
                            [
                                ("appearance-light", Appearance::Light),
                                ("appearance-dark", Appearance::Dark),
                            ]
                            .map(|(key, appearance)| {
                                let selected = s.appearance == appearance;
                                button(
                                    palette,
                                    key,
                                    appearance.label(),
                                    selected,
                                    false,
                                    move |s, _| {
                                        s.set_appearance(appearance);
                                    },
                                )
                                .checked(selected)
                            }),
                        ),
                    )
                    .children(
                        s.appearance_error
                            .as_deref()
                            .map(|message| empty_message(palette, message)),
                    ),
            )
            .child(
                panel(palette)
                    .key("startup-settings")
                    .child(heading(palette, "Startup", 2))
                    .child(
                        checkbox_row(
                            palette,
                            "start-with-windows",
                            "Start with Windows",
                            s.start_with_windows,
                        )
                        .on_press(State::toggle_start_with_windows),
                    )
                    .children(
                        s.startup_error
                            .as_deref()
                            .map(|message| empty_message(palette, message)),
                    ),
            )
            .children(sync_settings(palette, s))
            .child(idle)
            .child(cutoff)
            .child(aliases_and_groups(palette, s, compact, cx).min_h(last_section_height)),
    )
}

fn settings_navigation(
    palette: Appearance,
    s: &State,
    cx: &Cx<State>,
    compact: bool,
    inset: f32,
) -> El {
    let sections: Vec<_> = [
        ("settings-appearance", "Appearance", "appearance-settings"),
        ("settings-startup", "Startup", "startup-settings"),
        ("settings-account", "Account", "sync-settings"),
        ("settings-idle", "Idle detection", "idle-settings"),
        ("settings-timetable", "Timetable", "cutoff"),
        ("settings-apps", "Apps & groups", "aliases-content"),
    ]
    .into_iter()
    .filter(|(_, _, target)| {
        *target != "sync-settings" || s.sync.is_some() || s.sync_error.is_some()
    })
    .collect();
    let reading_line = cx.layout_with("page", |rect| rect[1]).unwrap_or(0.0) + 32.0;
    let mut active = sections[0].2;
    for &(_, _, target) in &sections {
        if cx
            .window_layout_with(target, move |rect| rect[1] <= reading_line)
            .unwrap_or(false)
        {
            active = target;
        }
    }
    let links = row()
        .w_full()
        .max_w(SETTINGS_WIDTH)
        .gap(if compact { 4.0 } else { 6.0 })
        .role("navigation")
        .label("Settings sections")
        .flex_wrap()
        .children(sections.into_iter().map(|(key, title, target)| {
            let selected = active == target;
            button(palette, key, title, selected, false, move |_, tx| {
                tx.scroll_key_to(target, SETTINGS_SECTION_INSET);
            })
            .checked(selected)
            .px(if compact { 4.0 } else { 13.0 })
        }));
    col()
        .key("settings-navigation")
        .w_full()
        .fill(palette.color(SURFACE))
        .child(
            row()
                .w_full()
                .px(inset)
                .py(7.0)
                .justify_center()
                .child(links),
        )
        .child(separator(palette))
}

fn sync_settings(palette: Appearance, s: &State) -> Option<El> {
    let card = panel(palette)
        .key("sync-settings")
        .child(heading(palette, "Account sync", 2));
    if let Some(error) = &s.sync_error {
        return Some(card.child(empty_message(palette, error)));
    }
    let client = s.sync.as_ref()?;
    let busy = client.is_busy();
    let controls = row().gap(8.0).flex_wrap();
    let mut card = if client.is_signed_in() {
        card.child(
            label(
                format!("Signed in as {}", client.username.text),
                BODY,
                palette.color(INK),
            )
            .wrap(),
        )
        .child(
            controls
                .child(button(
                    palette,
                    "sync-now",
                    "Sync now",
                    true,
                    busy,
                    |s, _| {
                        if let Some(client) = &mut s.sync {
                            client.sync_now();
                        }
                    },
                ))
                .child(button(
                    palette,
                    "sync-logout",
                    "Sign out",
                    false,
                    busy,
                    |s, _| s.logout_sync(),
                )),
        )
    } else {
        let create = client.creating_account;
        let (title, detail, action, alternate) = if create {
            (
                "Create an account",
                "Use this account on each PC to see the same activity history.",
                "Create account",
                "Back to sign in",
            )
        } else {
            (
                "Sign in",
                "Sign in with the same Molo account on each PC to see your combined activity.",
                "Sign in",
                "Create an account",
            )
        };
        let username = text_input(&client.username, BODY)
            .key("sync-username-input")
            .label("Username")
            .single_line()
            .w_full()
            .color(palette.color(INK))
            .caret(palette.color(ACCENT), palette.color(HIGHLIGHT))
            .on_edit(|s: &mut State| &mut s.sync.as_mut().unwrap().username)
            .on_submit(|_: &mut State, tx| tx.focus("sync-password-input", true));
        let mut form = col()
            .w_full()
            .max_w(460.0)
            .gap(12.0)
            .child(
                label(title, TextStyle::new(20.0, 620.0), palette.color(INK))
                    .role("heading")
                    .level(3),
            )
            .child(empty_message(palette, detail))
            .child(
                col()
                    .gap(5.0)
                    .child(label("Username", BODY, palette.color(INK)))
                    .child(account_input(palette).pr(12.0).child(username)),
            )
            .child(
                col()
                    .gap(5.0)
                    .child(label("Password", BODY, palette.color(INK)))
                    .child(sync_password_field(palette, client))
                    .children(
                        create.then(|| empty_message(palette, "Use at least 12 characters.")),
                    ),
            )
            .child(
                controls
                    .child(button(
                        palette,
                        "sync-submit",
                        action,
                        true,
                        busy,
                        |s, _| s.login_sync(),
                    ))
                    .child(button(
                        palette,
                        "sync-switch-mode",
                        alternate,
                        false,
                        busy,
                        |s, tx| {
                            if let Some(client) = &mut s.sync {
                                client.switch_auth_mode();
                                tx.focus("sync-username-input", true);
                            }
                        },
                    )),
            );
        if !client.status.is_empty() {
            form = form.child(label(&client.status, BODY, palette.color(ACCENT)).wrap());
        }
        card.child(form).child(empty_message(palette,
            "Sync includes existing activity, browser titles, domains, groups, and tracking settings.",
        ))
    };
    if client.is_signed_in() && !client.status.is_empty() {
        card = card.child(label(&client.status, BODY, palette.color(ACCENT)).wrap());
    }
    Some(
        card.child(separator(palette)).child(
            row()
                .center_y()
                .gap(8.0)
                .child(label("Server", BODY, palette.color(MUTED)))
                .child(
                    label(&client.server, BODY, palette.color(INK))
                        .min_w(0.0)
                        .truncate()
                        .help_when_truncated(&client.server),
                ),
        ),
    )
}

fn account_input(palette: Appearance) -> El {
    row()
        .w_full()
        .h(46.0)
        .pl(12.0)
        .center_y()
        .radius(8.0)
        .fill(palette.color(BASE))
        .border(1.0, palette.color(LINE))
        .focus_within_ring(2.0, 1.0, palette.color(ACCENT))
}

fn sync_password_field(palette: Appearance, client: &crate::sync::Client) -> El {
    let visible = client.password_visible;
    let action = if visible {
        "Hide password"
    } else {
        "Show password"
    };
    let ink = palette.color(ACCENT);
    let mut eye = rune::Shape::new()
        .stroke(
            vec![
                [2.0, 10.0],
                [5.0, 6.5],
                [8.0, 5.0],
                [12.0, 5.0],
                [15.0, 6.5],
                [18.0, 10.0],
                [15.0, 13.5],
                [12.0, 15.0],
                [8.0, 15.0],
                [5.0, 13.5],
                [2.0, 10.0],
            ],
            1.5,
            ink,
        )
        .stroke(
            vec![
                [10.0, 7.5],
                [12.0, 8.5],
                [12.5, 10.0],
                [12.0, 11.5],
                [10.0, 12.5],
                [8.0, 11.5],
                [7.5, 10.0],
                [8.0, 8.5],
                [10.0, 7.5],
            ],
            1.4,
            ink,
        );
    if visible {
        eye = eye.line([3.0, 17.0], [17.0, 3.0], 1.5, rune::LineCap::Round, ink);
    }
    account_input(palette)
        .gap(6.0)
        .child(
            text_input(&client.password, BODY)
                .key("sync-password-input")
                .label("Password")
                .single_line()
                .secure()
                .revealed(visible)
                .min_w(0.0)
                .grow(1.0)
                .color(palette.color(INK))
                .caret(palette.color(ACCENT), palette.color(HIGHLIGHT))
                .on_edit(|s: &mut State| &mut s.sync.as_mut().unwrap().password)
                .on_submit(|s: &mut State, _| s.login_sync()),
        )
        .child(
            el().key("sync-password-visibility")
                .size(44.0, 44.0)
                .radius(7.0)
                .center()
                .role("button")
                .label(action)
                .help(action)
                .focusable(true)
                .focus_ring(2.0, -3.0, ink)
                .hover(palette.color(SELECTED))
                .on_press(|s: &mut State| {
                    if let Some(client) = &mut s.sync {
                        client.password_visible = !client.password_visible;
                    }
                })
                .child(
                    el().size(20.0, 20.0)
                        .a11y_hidden()
                        .shape(eye.view_box(20.0, 20.0)),
                ),
        )
}

fn comparison(total: i64, previous: i64, today: bool) -> String {
    let period = if today {
        "yesterday"
    } else {
        "the previous day"
    };
    let delta = total - previous;
    if delta.abs() < 1_000 {
        format!("Same as {period} · {} recorded", duration(previous))
    } else {
        let sign = if delta > 0 { "+" } else { "−" };
        format!(
            "{sign}{} vs {period} · {} recorded",
            duration(delta.abs()),
            duration(previous)
        )
    }
}

fn timetable(palette: Appearance, s: &State, compact: bool) -> El {
    let mut log = panel(palette)
        .key("timetable")
        .w_full()
        .child(heading(palette, "Timetable", 2))
        .child(
            search_field(
                palette,
                "timetable-search",
                "Search apps, pages, or times",
                &s.timetable_search,
                State::edit_timetable_search,
            )
            .max_w(412.0),
        );
    let query = search_query(&s.timetable_search);
    let visible = s
        .sessions
        .iter()
        .filter(|session| session.meets_cutoff(s.cutoff));
    if visible.clone().next().is_none() {
        let message = if s.sessions.is_empty() {
            "No focus sessions for this date.".into()
        } else {
            format!("No sessions met the {}s cutoff.", s.cutoff)
        };
        return log
            .child(separator(palette))
            .child(label(message, BODY, palette.color(MUTED)).wrap());
    }
    let matched: Vec<_> = visible
        .filter_map(|session| {
            if session.app.matches(&query)
                || session.device.label().to_lowercase().contains(&query)
                || time(session.start).contains(&query)
                || time(session.end).contains(&query)
                || duration(session.end - session.start).contains(&query)
            {
                return Some((session, Vec::new()));
            }
            let titles: Vec<_> = s
                .timetable_titles
                .as_ref()
                .and_then(|titles| titles.get(&session.id))
                .into_iter()
                .flatten()
                .filter(|title| title.to_lowercase().contains(&query))
                .collect();
            (!titles.is_empty()).then_some((session, titles))
        })
        .collect();
    if matched.is_empty() {
        return log
            .child(separator(palette))
            .child(empty_message(palette, "No matching sessions."));
    }
    if !compact {
        log = log.child(
            row()
                .center_y()
                .gap(8.0)
                .child(
                    label("APP", LABEL, palette.color(MUTED))
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(label("START / END", LABEL, palette.color(MUTED)).w(143.0))
                .child(label("DURATION", LABEL, palette.color(MUTED)).w(68.0)),
        );
    }
    let show_devices = s.sessions.iter().any(|session| !session.device.local);
    for (session, titles) in matched {
        log = log.child(separator(palette)).child(session_row(
            palette,
            s,
            session,
            &titles,
            compact,
            show_devices,
        ));
    }
    log
}

fn session_row(
    palette: Appearance,
    s: &State,
    session: &Session,
    matching_titles: &[&String],
    compact: bool,
    show_devices: bool,
) -> El {
    let id = session.id;
    let browser = session.app.id.browser_brand().is_some();
    let expanded = browser && s.expanded == Some(id);
    let mut app = row()
        .center_y()
        .min_w(0.0)
        .grow(1.0)
        .gap(8.0)
        .child(app_mark(palette, s, &session.app.id.key))
        .child(
            label(session.app.label(), BODY, palette.color(INK))
                .min_w(0.0)
                .truncate(),
        );
    if browser {
        app = app.child(label(
            if expanded { "⌄" } else { "›" },
            BODY,
            palette.color(MUTED),
        ));
    }
    if show_devices {
        let device = session.device.label();
        app = app.child(
            el().min_w(0.0)
                .max_w(if compact { 126.0 } else { 178.0 })
                .px(6.0)
                .py(3.0)
                .radius(5.0)
                .fill(palette.color(BASE))
                .child(
                    label(&device, TextStyle::new(11.0, 560.0), palette.color(ACCENT))
                        .min_w(0.0)
                        .truncate()
                        .help_when_truncated(&device),
                ),
        );
    }
    let time_row = row()
        .center_y()
        .gap(8.0)
        .child(
            label(
                format!("{}–{}", time(session.start), time(session.end)),
                TIME,
                palette.color(MUTED),
            )
            .w(143.0),
        )
        .child(
            label(
                duration(session.end - session.start),
                TIME,
                palette.color(INK),
            )
            .w(68.0),
        );
    let mut entry = if compact {
        col().gap(5.0)
    } else {
        row().center_y().gap(8.0)
    };
    entry = entry
        .key(format!("session:{id}"))
        .min_h(if browser { 44.0 } else { 34.0 })
        .child(app)
        .child(time_row);
    if browser {
        entry = entry
            .role("button")
            .label(format!("{} page titles", session.app.label()))
            .expanded(expanded)
            .focusable(true)
            .focus_ring(2.0, 2.0, palette.color(ACCENT))
            .radius(8.0)
            .hover(palette.color(BASE))
            .on_press(move |s: &mut State| {
                s.expanded = (s.expanded != Some(id)).then_some(id);
                s.refresh_pages();
            });
    }
    let mut group = col().gap(6.0).child(entry);
    if expanded {
        if s.pages.is_empty() {
            group = group.child(
                label(
                    "No page titles recorded for this session.",
                    BODY,
                    palette.color(MUTED),
                )
                .wrap(),
            );
        }
        for page in &s.pages {
            let item = if compact {
                col().gap(4.0)
            } else {
                row().center_y().gap(8.0)
            };
            group = group.child(
                item.key(format!("browser-page:{}", page.start))
                    .px(12.0)
                    .py(8.0)
                    .radius(8.0)
                    .fill(palette.color(BASE))
                    .child(
                        label(&page.title, BODY, palette.color(INK))
                            .min_w(0.0)
                            .grow(1.0)
                            .wrap(),
                    )
                    .child(label(
                        format!(
                            "{}–{}  ·  {}",
                            time(page.start),
                            time(page.end),
                            duration(page.end - page.start)
                        ),
                        TIME,
                        palette.color(MUTED),
                    )),
            );
        }
    } else if !matching_titles.is_empty() {
        group = group.child(
            label(matching_titles[0], BODY, palette.color(MUTED))
                .px(16.0)
                .truncate(),
        );
        if matching_titles.len() > 1 {
            group = group.child(
                label(
                    format!("{} more matching pages", matching_titles.len() - 1),
                    LABEL,
                    palette.color(MUTED),
                )
                .px(16.0),
            );
        }
    }
    group
}

fn calendar(palette: Appearance, s: &State, compact: bool) -> El {
    let month_controls = row()
        .gap(6.0)
        .center_y()
        .child(button(
            palette,
            "previous-month",
            "Previous",
            false,
            s.month <= s.first.with_day(1).unwrap(),
            |s, _| s.step_month(false),
        ))
        .child(button(
            palette,
            "this-month",
            "This month",
            false,
            s.month == s.today.with_day(1).unwrap(),
            |s, _| s.show_month(s.today.with_day(1).unwrap()),
        ))
        .child(button(
            palette,
            "next-month",
            "Next",
            false,
            s.month >= s.today.with_day(1).unwrap(),
            |s, _| s.step_month(true),
        ));
    let month_header = if compact {
        col().gap(8.0)
    } else {
        row().center_y().gap(12.0)
    };
    let month_header = month_header
        .child(heading(palette, &s.month.format("%B %Y").to_string(), 2).grow(1.0))
        .child(month_controls);
    let weekdays =
        row()
            .w_full()
            .gap(4.0)
            .children(
                ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].map(|name| {
                    el().w(0.0)
                        .grow(1.0)
                        .center()
                        .child(label(name, LABEL, palette.color(MUTED)))
                }),
            );
    let offset = s.month.weekday().num_days_from_monday() as i64;
    let mut grid = col().w_full().gap(4.0).child(weekdays);
    for week in 0..6 {
        let mut days = row().w_full().gap(4.0);
        for column in 0..7 {
            let index = week * 7 + column - offset;
            let day = (index >= 0)
                .then(|| s.month.checked_add_days(Days::new(index as u64)))
                .flatten()
                .filter(|day| day.month() == s.month.month());
            days = days.child(match day {
                Some(date) => calendar_day(palette, s, date, compact),
                None => el().w(0.0).grow(1.0),
            });
        }
        grid = grid.child(days);
    }
    col()
        .key("calendar-content")
        .w_full()
        .gap(16.0)
        .child(heading(palette, "Calendar", 1))
        .child(
            panel(palette)
                .key("calendar-month")
                .padding(if compact { 10.0 } else { 22.0 })
                .child(month_header)
                .child(grid),
        )
}

fn calendar_day(palette: Appearance, s: &State, day: chrono::NaiveDate, compact: bool) -> El {
    let total = s.month_totals[day.day0() as usize];
    let active = day <= s.today;
    let selected = day == s.day;
    let name = format!("{}, {} recorded", day.format("%A, %B %-d"), duration(total));
    let tone = if selected {
        PAPER
    } else if active {
        INK
    } else {
        MUTED
    };
    let short_total = match total / 1000 {
        0..=59 => "<1m".into(),
        60..=3599 => format!("{}m", total / 60_000),
        _ => format!("{}h{:02}", total / 3_600_000, total / 60_000 % 60),
    };
    let mut tile = col()
        .key(format!("date:{day}"))
        .w(0.0)
        .grow(1.0)
        .min_h(if compact { 54.0 } else { 72.0 })
        .radius(8.0)
        .center()
        .gap(3.0)
        .fill(palette.color(if selected {
            FOREST
        } else if total > 0 {
            SELECTED
        } else {
            BASE
        }))
        .child(label(day.day().to_string(), BODY, palette.color(tone)));
    if total > 0 {
        tile = tile.child(label(
            if compact {
                short_total
            } else {
                duration(total)
            },
            LABEL,
            palette.color(tone),
        ));
    }
    if active {
        tile = tile
            .role("button")
            .label(&name)
            .help(name)
            .focusable(true)
            .focus_ring(2.0, 1.0, palette.color(ACCENT))
            .hover(palette.color(if selected {
                FOREST_HOVER
            } else {
                SELECTED_HOVER
            }))
            .on_press_tx(move |s: &mut State, tx| {
                s.show_screen(Screen::Activity);
                s.select_day(day);
                tx.scroll_to_instant("page", 0.0, 0.0);
            });
    }
    tile
}

fn pause_control(palette: Appearance, s: &State) -> El {
    let name = if s.paused {
        "Resume tracking"
    } else {
        "Pause tracking"
    };
    let icon = if s.paused {
        label("▶", TextStyle::new(15.0, 500.0), palette.color(ACCENT))
    } else {
        row()
            .center()
            .gap(3.0)
            .children([0, 1].map(|_| el().size(3.0, 13.0).radius(1.0).fill(palette.color(ACCENT))))
    };
    row()
        .center_y()
        .gap(8.0)
        .child(
            row()
                .key("pause")
                .role("button")
                .label(name)
                .help(name)
                .focusable(true)
                .focus_ring(2.0, 2.0, palette.color(ACCENT))
                .size(44.0, 44.0)
                .center()
                .radius(10.0)
                .fill(palette.color(BASE))
                .hover(palette.color(SELECTED))
                .motion(motion::SNAPPY)
                .on_press(|s: &mut State| s.toggle_pause())
                .child(icon),
        )
        .child(label(
            if s.paused {
                "Paused"
            } else if s.idle {
                "Idle"
            } else {
                "Tracking"
            },
            BODY,
            palette.color(MUTED),
        ))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let palette = s.appearance;
    let viewport = cx.layout_size("window");
    let compact = viewport.is_some_and(|[width, _]| width < 690.0);
    let navigation = row().center_y().gap(6.0).flex_wrap().children(
        [
            ("activity-tab", "Activity", Screen::Activity),
            ("calendar-tab", "Calendar", Screen::Calendar),
            ("reports-tab", "Reports", Screen::Reports),
            ("settings-tab", "Settings", Screen::Settings),
        ]
        .map(|(key, title, screen)| {
            button(
                palette,
                key,
                title,
                s.screen == screen,
                false,
                move |s, tx| {
                    s.show_screen(screen);
                    tx.scroll_to_instant("page", 0.0, 0.0);
                },
            )
        }),
    );
    let brand = row()
        .center_y()
        .gap(9.0)
        .grow(1.0)
        .child(
            row()
                .size(32.0, 32.0)
                .center()
                .gap(2.0)
                .radius(8.0)
                .fill(palette.color(FOREST))
                .child(el().size(3.0, 8.0).radius(1.0).fill(palette.color(LIME)))
                .child(el().size(3.0, 16.0).radius(1.0).fill(palette.color(LIME)))
                .child(el().size(3.0, 12.0).radius(1.0).fill(palette.color(LIME))),
        )
        .child(label(
            "Molo Tracker",
            TextStyle::new(17.0, 650.0).tracking(-0.4),
            palette.color(INK),
        ));
    let header = if compact {
        col().gap(8.0)
    } else {
        row().center_y().gap(18.0)
    };
    let inset = if compact { 14.0 } else { 30.0 };

    let content = match s.screen {
        Screen::Activity => activity(palette, s, compact),
        Screen::Calendar => calendar(palette, s, compact),
        Screen::Reports => reports::view(palette, s, compact),
        Screen::Settings => settings(palette, s, compact, cx),
    };
    let mut page = col()
        .key("page-content")
        .w_full()
        .px(inset)
        .py(20.0)
        .gap(12.0)
        .child(content.transition(Transition::slide()));
    if let Some(message) = s
        .tracking_error
        .as_ref()
        .or_else(|| s.notice.as_ref().filter(|_| s.screen != Screen::Settings))
    {
        page = page.child(label(message, BODY, palette.color(MUTED)).wrap());
    }
    col()
        .key("window")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(palette.color(BASE))
        .child(
            header
                .w_full()
                .px(inset)
                .py(12.0)
                .fill(palette.color(SURFACE))
                .child(
                    row()
                        .center_y()
                        .gap(10.0)
                        .grow(1.0)
                        .child(brand)
                        .child(pause_control(palette, s)),
                )
                .child(navigation),
        )
        .child(separator(palette))
        .children(
            (s.screen == Screen::Settings)
                .then(|| settings_navigation(palette, s, cx, compact, inset)),
        )
        .child(
            col()
                .key("page")
                .w_full()
                .min_h(0.0)
                .grow(1.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(page),
        )
        .children(viewport.and_then(|size| drag_ghost(palette, s, size)))
}
