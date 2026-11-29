use std::f64::consts::TAU;

use rune::Shape;

use super::*;
use crate::report::{self, GroupUsage, Period};

pub(super) fn view(palette: Appearance, s: &State, compact: bool) -> El {
    let period = s.report_period;
    let start = period.start(s.report_date);
    let end = period.adjacent(start, true).unwrap();
    let previous = period.adjacent(start, false).unwrap();
    let current = period.start(s.today);
    let dates = report::date_range(start, end.min(s.today.succ_opt().unwrap()));
    let baseline = if period == Period::Daily && s.report_date == s.today {
        "Compared with yesterday".into()
    } else {
        format!("Compared with {}", report::date_range(previous, start))
    };
    let switch = row().gap(6.0).flex_wrap().children(
        [
            ("daily", Period::Daily),
            ("weekly", Period::Weekly),
            ("monthly", Period::Monthly),
        ]
        .map(|(key, option)| {
            button(
                palette,
                key,
                option.label(),
                period == option,
                false,
                move |s, _| {
                    s.report_period = option;
                    s.report_group = None;

                    s.refresh_report();
                },
            )
            .checked(period == option)
        }),
    );
    let navigation = row()
        .gap(10.0)
        .center_y()
        .min_w(0.0)
        .child(period_arrow(palette, false, start <= period.start(s.first)))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(4.0)
                .child(
                    label(dates, TextStyle::new(18.0, 620.0), palette.color(INK))
                        .align(rune::Align::Center)
                        .wrap(),
                )
                .child(
                    label(baseline, BODY, palette.color(MUTED))
                        .align(rune::Align::Center)
                        .wrap(),
                ),
        )
        .child(period_arrow(palette, true, start >= current));
    let jump_label = match period {
        Period::Daily => "Today",
        Period::Weekly => "This week",
        Period::Monthly => "This month",
    };
    let period_controls = switch.children((start < current).then(|| {
        button(
            palette,
            "report-current",
            jump_label,
            false,
            false,
            |s, _| {
                s.report_date = s.today;
                s.report_group = None;

                s.refresh_report();
            },
        )
    }));
    let controls = if compact {
        col().gap(12.0).child(period_controls).child(navigation)
    } else {
        row()
            .center_y()
            .gap(16.0)
            .child(
                el().grow(1.0)
                    .min_w(0.0)
                    .child(navigation.w_full().max_w(400.0)),
            )
            .child(period_controls)
    };
    let filters = panel(palette)
        .key("report-filters")
        .padding(if compact { 14.0 } else { 18.0 })
        .child(controls)
        .children((s.report_devices.len() > 1).then(|| separator(palette)))
        .children((s.report_devices.len() > 1).then(|| device_filter(palette, s)));
    let report_views = row()
        .gap(6.0)
        .flex_wrap()
        .child(
            button(
                palette,
                "reports-apps-view",
                "Overview",
                !s.report_websites,
                false,
                |s, _| {
                    s.report_websites = false;
                },
            )
            .checked(!s.report_websites),
        )
        .child(
            button(
                palette,
                "reports-websites-view",
                "Websites",
                s.report_websites,
                false,
                |s, _| {
                    s.report_websites = true;
                },
            )
            .checked(s.report_websites),
        );

    let total = s.report.total;
    let prior = s.report.previous;
    let metrics = if compact {
        col().gap(12.0)
    } else {
        row().center_y().gap(30.0)
    };
    let summary = col()
        .key("report-summary")
        .w_full()
        .radius(15.0)
        .fill(palette.color(FOREST))
        .padding(22.0)
        .child(
            metrics
                .child(metric(
                    palette,
                    "FOCUS TIME",
                    duration(total.time),
                    time_change(total.time - prior.time),
                ))
                .child(metric(
                    palette,
                    "FOCUS SESSIONS",
                    total.sessions.to_string(),
                    signed(total.sessions - prior.sessions),
                )),
        );

    let report = col()
        .key("reports-content")
        .w_full()
        .gap(16.0)
        .child(heading(palette, "Reports", 1))
        .child(filters)
        .child(report_views);
    if s.report_websites {
        report.child(websites(palette, s, compact))
    } else {
        report
            .child(summary)
            .children(device_breakdown(palette, s))
            .child(groups(palette, s, compact))
            .child(apps(palette, s, compact))
    }
}

fn period_arrow(palette: Appearance, next: bool, disabled: bool) -> El {
    let (key, name) = if next {
        ("report-next", "Next period")
    } else {
        ("report-prev", "Previous period")
    };
    let points = if next {
        vec![[5.0, 3.0], [10.0, 8.0], [5.0, 13.0]]
    } else {
        vec![[10.0, 3.0], [5.0, 8.0], [10.0, 13.0]]
    };
    button(palette, key, "", false, disabled, move |s, _| {
        s.step_report(next)
    })
    .size(44.0, 44.0)
    .px(0.0)
    .label(name)
    .child(
        el().size(16.0, 16.0).shape(
            Shape::new()
                .stroke(points, 1.8, palette.color(INK))
                .view_box(16.0, 16.0),
        ),
    )
}

fn device_filter(palette: Appearance, s: &State) -> El {
    col()
        .gap(6.0)
        .child(label("Device", BODY, palette.color(MUTED)))
        .child(
            row()
                .gap(6.0)
                .flex_wrap()
                .role("group")
                .label("Report device")
                .child(
                    button(
                        palette,
                        "report-all-devices",
                        "All devices",
                        s.report_device.is_none(),
                        false,
                        |s, _| {
                            s.load_report(None);
                        },
                    )
                    .checked(s.report_device.is_none()),
                )
                .children(s.report_devices.iter().map(|device| {
                    let id = device.id.clone();
                    let key = format!("report-filter-device:{id}");
                    let selected = s.report_device.as_ref() == Some(&id);
                    button(
                        palette,
                        &key,
                        &device.label(),
                        selected,
                        false,
                        move |s, _| {
                            s.load_report(Some(id.clone()));
                        },
                    )
                    .max_w(300.0)
                    .checked(selected)
                })),
        )
}

fn device_breakdown(palette: Appearance, s: &State) -> Option<El> {
    let devices = &s.report.devices;
    if devices.is_empty() {
        return None;
    }
    let mut card =
        panel(palette)
            .key("report-devices")
            .child(heading(palette, "Time by device", 2));
    if devices.iter().map(|device| device.time).sum::<i64>() > s.report.total.time {
        card = card.child(empty_message(
            palette,
            "Device totals include overlapping time. The combined total counts it once.",
        ));
    }
    let entries = col().gap(8.0).children(devices.iter().map(|usage| {
        row()
            .key(format!("report-device:{}", usage.device.id))
            .center_y()
            .gap(12.0)
            .child(
                label(usage.device.label(), BODY, palette.color(INK))
                    .grow(1.0)
                    .min_w(0.0)
                    .wrap(),
            )
            .child(label(duration(usage.time), TIME, palette.color(INK)))
    }));
    Some(card.child(entries))
}

fn websites(palette: Appearance, s: &State, compact: bool) -> El {
    let domains = &s.report.websites;
    let total: i64 = domains.iter().map(|site| site.total()).sum();
    let previous: i64 = domains.iter().map(|site| site.previous).sum();
    let mut card = panel(palette)
        .key("report-websites")
        .child(heading(palette, "Websites by domain", 2))
        .child(
            search_field(
                palette,
                "report-website-search",
                "Search domains or groups",
                &s.report_website_search,
                |s| &mut s.report_website_search,
            )
            .max_w(412.0),
        );
    if domains.is_empty() {
        return card.child(label("No website time recorded for these dates. New Chrome and Firefox activity will appear here when a domain is available.", BODY, palette.color(MUTED)).wrap());
    }

    card = card.child(
        row()
            .gap(8.0)
            .center_y()
            .flex_wrap()
            .child(label(
                format!("{} recorded", duration(total)),
                BODY,
                palette.color(INK),
            ))
            .child(label(
                format!("{} vs previous period", time_change(total - previous)),
                TIME,
                palette.color(MUTED),
            )),
    );
    let query = search_query(&s.report_website_search);
    let matching = domains.iter().filter(|site| {
        site.domain.to_lowercase().contains(&query)
            || site
                .group
                .as_ref()
                .is_some_and(|group| group.to_lowercase().contains(&query))
    });
    if matching.clone().next().is_none() {
        return card.child(empty_message(palette, "No matching domains."));
    }
    if !compact {
        card = card.child(
            row()
                .gap(10.0)
                .child(
                    label("DOMAIN", LABEL, palette.color(MUTED))
                        .min_w(0.0)
                        .grow(1.0),
                )
                .child(label("GROUP", LABEL, palette.color(MUTED)).w(128.0))
                .child(label("CHROME", LABEL, palette.color(MUTED)).w(94.0))
                .child(label("FIREFOX", LABEL, palette.color(MUTED)).w(94.0))
                .child(label("TOTAL / CHANGE", LABEL, palette.color(MUTED)).w(190.0)),
        );
    }
    for site in matching {
        let time = format!(
            "{}  ({})",
            duration(site.total()),
            time_change(site.total() - site.previous)
        );
        let domain = label(&site.domain, BODY, palette.color(INK))
            .min_w(0.0)
            .grow(1.0)
            .truncate()
            .help_when_truncated(&site.domain);
        let group_name = site.group.as_deref().unwrap_or("");
        let group = label(group_name, BODY, palette.color(MUTED))
            .truncate()
            .help_when_truncated(group_name);
        let entry = if compact {
            col()
                .gap(5.0)
                .child(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(domain)
                        .child(group.max_w(110.0)),
                )
                .child(
                    label(
                        format!(
                            "{}  ·  Chrome {}  /  Firefox {}",
                            time,
                            duration(site.chrome),
                            duration(site.firefox)
                        ),
                        TIME,
                        palette.color(MUTED),
                    )
                    .wrap(),
                )
        } else {
            row()
                .center_y()
                .gap(10.0)
                .min_h(34.0)
                .child(domain)
                .child(group.w(128.0))
                .child(label(duration(site.chrome), TIME, palette.color(MUTED)).w(94.0))
                .child(label(duration(site.firefox), TIME, palette.color(MUTED)).w(94.0))
                .child(label(time, TIME, palette.color(INK)).w(190.0))
        };
        card = card
            .child(separator(palette))
            .child(entry.key(format!("domain:{}", site.domain)));
    }
    card
}

fn group_websites(palette: Appearance, s: &State) -> Option<El> {
    let group = s
        .report
        .groups
        .iter()
        .find(|group| Some(&group.key) == s.report_group.as_ref())?;
    let sites = s.report.websites.iter().filter(|site| {
        site.group
            .as_ref()
            .is_some_and(|name| name.to_lowercase() == group.key)
    });
    if sites.clone().next().is_none() {
        return None;
    }
    Some(
        col()
            .gap(8.0)
            .key("report-group-websites")
            .child(label("Websites", BODY, palette.color(MUTED)))
            .children(sites.map(|site| {
                row()
                    .key(format!("group-domain:{}", site.domain))
                    .gap(10.0)
                    .center_y()
                    .child(
                        label(&site.domain, BODY, palette.color(INK))
                            .min_w(0.0)
                            .grow(1.0)
                            .wrap(),
                    )
                    .child(label(
                        format!(
                            "{}  ({})",
                            duration(site.total()),
                            time_change(site.total() - site.previous)
                        ),
                        TIME,
                        palette.color(INK),
                    ))
            })),
    )
}

fn metric(palette: Appearance, title: &str, value: String, change: String) -> El {
    col()
        .grow(1.0)
        .gap(5.0)
        .child(label(title, LABEL, palette.color(PALE)))
        .child(
            row()
                .items_end()
                .gap(10.0)
                .flex_wrap()
                .child(label(
                    value,
                    TextStyle::new(36.0, 550.0).tracking(-1.4),
                    palette.color(LIME),
                ))
                .child(label(change, TIME, palette.color(PAPER)).pb(5.0)),
        )
}

fn groups(palette: Appearance, s: &State, compact: bool) -> El {
    let total = s.report.total.time;
    let mut card = panel(palette)
        .key("report-groups")
        .child(heading(palette, "Time by group", 2));
    if s.report.groups.is_empty() {
        return card.child(
            label(
                "No focus sessions in either period.",
                BODY,
                palette.color(MUTED),
            )
            .wrap(),
        );
    }

    let mut legend = col().min_w(0.0).grow(1.0).gap(5.0);
    for (index, group) in s.report.groups.iter().enumerate() {
        legend = legend.child(group_row(palette, s, group, index, total));
    }
    if total > 0 {
        let size = if compact { 174.0 } else { 206.0 };
        let chart = col().center().child(group_pie(palette, s, size, total));
        let layout = if compact { col() } else { row().items_start() };
        card = card.child(layout.gap(18.0).child(chart).child(legend));
    } else {
        card = card
            .child(
                label(
                    "No focus time recorded in this period.",
                    BODY,
                    palette.color(MUTED),
                )
                .wrap(),
            )
            .child(legend);
    }
    card
}

fn group_row(palette: Appearance, s: &State, group: &GroupUsage, index: usize, total: i64) -> El {
    let key = group.key.clone();
    let selected = s.report_group.as_ref() == Some(&key);
    let share = if total == 0 {
        0.0
    } else {
        group.current.time as f64 * 100.0 / total as f64
    };
    let change = time_change(group.current.time - group.previous.time);
    let count = group.current.sessions;
    let noun = if count == 1 { "session" } else { "sessions" };
    let session_change = signed(count - group.previous.sessions);
    let name = format!(
        "{}, {:.1}%, {}, {count} {noun}",
        group.name,
        share,
        duration(group.current.time)
    );
    row()
        .key(format!("report-group:{key}"))
        .role("button")
        .label(name)
        .focusable(true)
        .focus_ring(2.0, 1.0, palette.color(ACCENT))
        .radius(8.0)
        .px(8.0)
        .py(6.0)
        .min_h(44.0)
        .center_y()
        .gap(8.0)
        .fill(palette.color(if selected { SELECTED } else { SURFACE }))
        .hover(palette.color(if selected { SELECTED_HOVER } else { BASE }))
        .on_press_tx(move |s: &mut State, tx| {
            s.report_group = (s.report_group.as_ref() != Some(&key)).then(|| key.clone());
            tx.scroll_into_view("report-apps");
        })
        .child(
            el().size(12.0, 12.0)
                .radius(3.0)
                .fill(group_color(palette, index)),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(label(&group.name, BODY, palette.color(INK)).wrap())
                .child(
                    label(
                        format!("{count} {noun} ({session_change})"),
                        TIME,
                        palette.color(MUTED),
                    )
                    .wrap(),
                ),
        )
        .child(
            col()
                .items_end()
                .child(label(
                    format!("{:.1}% · {}", share, duration(group.current.time)),
                    TIME,
                    palette.color(INK),
                ))
                .child(label(change, TIME, palette.color(MUTED))),
        )
        .child(label("›", BODY, palette.color(MUTED)))
}

fn group_color(palette: Appearance, index: usize) -> Color {
    let colors = [
        Swatch(0x315f49, 0x79b391),
        Swatch(0x969b51, 0xbac378),
        Swatch(0x3f7078, 0x74b7c4),
        Swatch(0xab7542, 0xda9d65),
        Swatch(0x705345, 0xb98f80),
        Swatch(0x769d7d, 0xa7ccac),
        Swatch(0x526381, 0x95aacd),
        Swatch(0xc3926d, 0xe5bc98),
    ];
    palette.color(colors[index % colors.len()])
}

fn group_pie(palette: Appearance, s: &State, size: f32, total: i64) -> El {
    const CENTER: f32 = 100.0;
    const RADIUS: f32 = 98.0;
    let mut shape = Shape::new().view_box(200.0, 200.0);
    let hover = s.report_pie_hover.map(|[x, y]| {
        let center = f64::from(size / 2.0);
        let angle = (f64::from(x) - center)
            .atan2(center - f64::from(y))
            .rem_euclid(TAU);
        (x, y, angle)
    });
    let mut tooltip = None;
    let mut offset = 0;
    for (index, group) in s
        .report
        .groups
        .iter()
        .enumerate()
        .filter(|(_, group)| group.current.time > 0)
    {
        let start = TAU * (offset as f64 / total as f64);
        offset += group.current.time;
        let end = TAU * (offset as f64 / total as f64);
        let steps = ((end - start) * 32.0).ceil().max(1.0) as usize;
        let mut points = Vec::with_capacity(steps + 2);
        points.push([CENTER, CENTER]);
        for step in 0..=steps {
            let angle = start + (end - start) * step as f64 / steps as f64;
            points.push([
                CENTER + RADIUS * angle.sin() as f32,
                CENTER - RADIUS * angle.cos() as f32,
            ]);
        }
        shape = shape.fill(points, group_color(palette, index));
        if let Some((x, y, angle)) = hover
            && start <= angle
            && angle < end
        {
            tooltip = Some(
                el().key("group-pie-tooltip")
                    .absolute(x - 0.5, y - 0.5)
                    .size(1.0, 1.0)
                    .help(&group.name)
                    .help_open(true),
            );
        }
    }

    el().key("group-pie")
        .size(size, size)
        .shape(shape)
        .children(tooltip)
        .on_pointer_move_local(move |s: &mut State, point, tx| {
            let center = size / 2.0;
            let radius = center * (RADIUS / CENTER);
            let hovered = ((point.x - center).hypot(point.y - center) <= radius)
                .then_some([point.x, point.y]);
            if s.report_pie_hover == hovered {
                tx.live_only();
            } else {
                s.report_pie_hover = hovered;
                tx.instant();
            }
        })
        .on_hover_change(|s: &mut State, inside, tx| {
            if inside || s.report_pie_hover.take().is_none() {
                tx.live_only();
            }
        })
        .on_drawn_layout_tx(|s: &mut State, _, tx| {
            if s.report_pie_hover.take().is_none() {
                tx.live_only();
            }
        })
}

fn apps(palette: Appearance, s: &State, compact: bool) -> El {
    let selected = s
        .report
        .groups
        .iter()
        .find(|g| Some(&g.key) == s.report_group.as_ref());
    let title = selected.map_or_else(
        || "App comparison".into(),
        |group| format!("Activity in {}", group.name),
    );
    let mut header = row()
        .center_y()
        .gap(8.0)
        .flex_wrap()
        .child(heading(palette, &title, 2).grow(1.0));
    if selected.is_some() {
        header = header.child(button(
            palette,
            "all-report-apps",
            "Clear group filter",
            false,
            false,
            |s, _| s.report_group = None,
        ));
    }
    let mut card = panel(palette)
        .key("report-apps")
        .child(header)
        .children(group_websites(palette, s));
    let apps = selected.map_or(&s.report.apps, |group| &group.apps);
    if apps.is_empty() {
        return card.child(empty_message(
            palette,
            if selected.is_some() {
                "No app time in this group."
            } else {
                "No app activity to compare."
            },
        ));
    }
    card = card.child(
        search_field(
            palette,
            "report-app-search",
            "Search report apps",
            &s.report_app_search,
            |s| &mut s.report_app_search,
        )
        .max_w(412.0),
    );
    let query = search_query(&s.report_app_search);
    let matching = apps.iter().filter(|usage| usage.app.matches(&query));
    if matching.clone().next().is_none() {
        return card.child(empty_message(palette, "No matching apps."));
    }
    if !compact {
        card = card.child(
            row()
                .gap(10.0)
                .child(label("APP", LABEL, palette.color(MUTED)).grow(1.0))
                .child(label("FOCUS TIME / CHANGE", LABEL, palette.color(MUTED)).w(215.0))
                .child(label("SESSIONS / CHANGE", LABEL, palette.color(MUTED)).w(160.0)),
        );
    }
    for usage in matching {
        let time = format!(
            "{}  ({})",
            duration(usage.current.time),
            time_change(usage.current.time - usage.previous.time)
        );
        let sessions = format!(
            "{}  ({})",
            usage.current.sessions,
            signed(usage.current.sessions - usage.previous.sessions)
        );
        let entry = if compact {
            col().gap(6.0)
        } else {
            row().center_y().gap(10.0)
        };
        let entry = entry
            .key(format!("report-app:{}", usage.app.id.key))
            .min_h(32.0)
            .child(
                row()
                    .center_y()
                    .gap(9.0)
                    .min_w(0.0)
                    .grow(1.0)
                    .child(app_mark(palette, s, &usage.app.id.key))
                    .child(
                        label(usage.app.label(), BODY, palette.color(INK))
                            .truncate()
                            .min_w(0.0)
                            .grow(1.0),
                    ),
            );
        card = card.child(separator(palette)).child(if compact {
            entry
                .child(label(format!("Focus  {time}"), TIME, palette.color(MUTED)))
                .child(label(
                    format!("Sessions  {sessions}"),
                    TIME,
                    palette.color(MUTED),
                ))
        } else {
            entry
                .child(label(time, TIME, palette.color(INK)).w(215.0))
                .child(label(sessions, TIME, palette.color(INK)).w(160.0))
        });
    }
    card
}

fn time_change(ms: i64) -> String {
    match ms {
        0 => "0s".into(),
        positive if positive > 0 => format!("+{}", duration(ms)),
        _ => format!("−{}", duration(ms.abs())),
    }
}

fn signed(value: i64) -> String {
    if value == 0 {
        "0".into()
    } else if value > 0 {
        format!("+{value}")
    } else {
        format!("−{}", value.abs())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use rune::{Env, Runtime};

    use super::*;
    use crate::store::{Store, Usage};

    fn pie_runtime(height: f32) -> Runtime<State> {
        fn view(s: &State, _: &mut Cx<State>) -> El {
            col()
                .h_full()
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(
                    col()
                        .pt(60.0)
                        .child(group_pie(Appearance::Light, s, 200.0, 3000)),
                )
        }
        let mut state = State::new(Store::open(Path::new(":memory:")).unwrap(), false);
        state.report.groups = [("Work", 2000), ("Games", 1000), ("Reading", 0)]
            .map(|(name, time)| GroupUsage {
                key: name.to_lowercase(),
                name: name.into(),
                current: Usage { time, sessions: 0 },
                ..GroupUsage::default()
            })
            .into();
        let mut rt = Runtime::new(state, view, (300.0, height), Env::new(true, 1.0));
        rt.frame(0.0);
        rt
    }

    #[test]
    fn pie_tooltip_tracks_the_slice_under_the_pointer() {
        let mut rt = pie_runtime(300.0);

        for (x, y, expected) in [
            (155.0, 160.0, Some("Work")),
            (175.0, 170.0, Some("Work")),
            (45.0, 160.0, Some("Games")),
            (5.0, 65.0, None),
            (155.0, 160.0, Some("Work")),
            (250.0, 160.0, None),
        ] {
            rt.pointer_move(x, y);
            rt.frame(0.2);
            let tooltip = rt.help_tooltip();
            assert_eq!(tooltip.map(|(text, _)| text), expected);
            if let Some((_, [left, top, width, _])) = tooltip {
                assert!(
                    (left + width / 2.0 - x).abs() <= 1.0,
                    "pointer x {x}, tooltip starts at {left} and is {width} wide"
                );
                assert!(top > y);
            }
        }
    }

    #[test]
    fn pie_tooltip_shows_above_the_pointer_when_the_chart_is_partly_offscreen() {
        let mut rt = pie_runtime(120.0);
        rt.pointer_move(125.0, 115.0);
        rt.frame(0.2);
        let (name, [left, top, width, height]) = rt.help_tooltip().unwrap();
        assert_eq!(name, "Work");
        assert!((left + width / 2.0 - 125.0).abs() <= 1.0);
        assert!(top + height < 115.0);

        rt.set_wheel_glide(false);
        rt.wheel(125.0, 115.0, -25.0);
        rt.frame(0.2);
        rt.frame(0.2);
        assert!(rt.help_tooltip().is_none());

        rt.pointer_move(126.0, 115.0);
        rt.frame(0.2);
        assert_eq!(rt.help_tooltip().map(|(name, _)| name), Some("Work"));
    }
}
