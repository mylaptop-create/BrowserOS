use crate::framework::{
    ToolCtx, ToolExecResult, ToolResult, error_result, parse_args, text_result,
};
use browseros_cdp::browser::TabGroupInfo;
use browseros_core::{CoreError, PageId, TabId, TargetError};
use futures_util::future::BoxFuture;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use tracing::warn;

// One literal behind both the description and the exported span (see `tabs`).
macro_rules! resume_guidance {
    () => {
        " To resume earlier work after a reconnect, pass the \
remembered group id as groupId on tabs action=\"new\" instead, which also makes \
that group's tabs read as yours again."
    };
}

/// The description's closing sentence, on resuming a task through its tab group. It holds for
/// a host that keeps each task's pages in a group of its own; a host that does not removes
/// exactly this span.
pub const RESUME_GUIDANCE: &str = resume_guidance!();

const DESCRIPTION: &str = concat!(
    "\
Manage tab groups: list groups, group pages, update a group (title/color/collapsed), \
ungroup pages, or close a group. Page ids come from the tabs tool. \
Passing an existing groupId with action=\"create\" moves those pages into that \
group, nothing more.",
    resume_guidance!()
);

#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum TabGroupsAction {
    #[default]
    List,
    Create,
    Update,
    Ungroup,
    Close,
}

#[derive(Debug, Clone, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum TabGroupColor {
    Grey,
    Blue,
    Red,
    Yellow,
    Green,
    Pink,
    Purple,
    Cyan,
    Orange,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct TabGroupsArgs {
    #[serde(default)]
    action: TabGroupsAction,
    /// Page ids for action="create" or "ungroup".
    pages: Option<Vec<u32>>,
    /// Group id. Required for "update"/"close". Optional on "create" to add pages to an existing group.
    #[serde(rename = "groupId")]
    group_id: Option<String>,
    /// Group title for "create"/"update".
    title: Option<String>,
    /// Group color for "update".
    color: Option<TabGroupColor>,
    /// Collapse/expand the group for "update".
    collapsed: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TabGroupWithPages {
    group_id: String,
    window_id: i64,
    title: String,
    color: String,
    collapsed: bool,
    page_ids: Vec<u32>,
}

#[derive(Debug, Deserialize)]
struct GroupsResult {
    groups: Vec<TabGroupInfo>,
}

#[derive(Debug, Deserialize)]
struct GroupResult {
    group: TabGroupInfo,
}

pub fn definition() -> crate::framework::ToolDef {
    super::def::<TabGroupsArgs>(
        "tab_groups",
        DESCRIPTION,
        Some(super::open_world_annotations()),
        handler,
    )
}

fn handler<'a>(
    raw: Value,
    ctx: &'a ToolCtx,
    response: &'a mut crate::response::ToolResponse,
) -> BoxFuture<'a, ToolExecResult<Option<ToolResult>>> {
    Box::pin(async move {
        let args: TabGroupsArgs = parse_args(raw)?;
        let result = match args.action {
            TabGroupsAction::List => {
                let groups: GroupsResult = serde_json::from_value(
                    ctx.browser
                        .cdp("Browser.getTabGroups", json!({}), None)
                        .await?,
                )?;
                let mut resolved = Vec::new();
                for group in groups.groups {
                    resolved.push(with_pages(ctx, group).await?);
                }
                let text = if resolved.is_empty() {
                    "(no tab groups)".to_string()
                } else {
                    resolved
                        .iter()
                        .map(format_group)
                        .collect::<Vec<_>>()
                        .join("\n")
                };
                text_result(
                    text,
                    Some(json!({ "groups": resolved, "count": resolved.len() })),
                )
            }
            TabGroupsAction::Create => {
                let Some(page_ids) = args.pages.as_deref().filter(|pages| !pages.is_empty()) else {
                    return Ok(Some(error_result("tab_groups create: pages is required.")));
                };
                if args.group_id.is_some() && args.title.is_some() {
                    return Ok(Some(error_result(
                        "tab_groups create: title cannot be set when adding pages to an existing groupId; use action=\"update\" to rename.",
                    )));
                }
                let tab_ids = to_tab_ids(ctx, page_ids).await?;
                // `Browser.createTabGroup` has no color parameter (the color
                // is auto-assigned), so a requested color is applied with
                // `Browser.updateTabGroup` once the new group exists. Adding
                // pages to an existing group (`groupId` given) is left alone:
                // it only moves pages, per the tool description.
                let is_new_group = args.group_id.is_none();
                let requested_color = args.color;
                let value = if let Some(group_id) = args.group_id {
                    ctx.browser
                        .cdp(
                            "Browser.addTabsToGroup",
                            json!({ "groupId": group_id, "tabIds": tab_ids }),
                            None,
                        )
                        .await?
                } else {
                    let mut params = json!({ "tabIds": tab_ids });
                    if let (Value::Object(object), Some(title)) = (&mut params, args.title) {
                        object.insert("title".to_string(), Value::String(title));
                    }
                    ctx.browser
                        .cdp("Browser.createTabGroup", params, None)
                        .await?
                };
                let mut group: GroupResult = serde_json::from_value(value)?;
                if is_new_group {
                    // The native sometimes creates the group on a tab id the browser
                    // replaces immediately, so the id it returned can be gone a moment
                    // later. Resolve the live id *before* any update: a colour aimed
                    // at the dead id fails while the group itself is fine — exactly
                    // how a requested colour was replaced by the auto-assigned palette
                    // colour under concurrent creates.
                    group.group = live_created_group(ctx, &group.group).await?;
                    if let Some(color) = requested_color {
                        let color = serde_json::to_value(color)?
                            .as_str()
                            .unwrap_or_default()
                            .to_string();
                        // An explicit color (including grey) is always applied: the
                        // auto-assigned color is not guaranteed to match. The update
                        // re-reads the group list and can still race the create's settle,
                        // so retry with backoff. Failing the call here would make a
                        // retrying caller create a duplicate group for one that exists,
                        // so on final failure keep the group and say which colour it has.
                        let params = json!({
                            "groupId": group.group.group_id.clone(),
                            "color": color,
                        });
                        let mut applied = false;
                        for attempt in 0..3u32 {
                            // The update's own reply is not proof: it can answer `Ok`
                            // while still reporting the auto-assigned colour (the
                            // create's settle is still in flight), and the requested
                            // colour then silently survives nowhere. So apply, then
                            // read the group back from a fresh listing and only stop
                            // when the listing agrees.
                            if let Err(error) = ctx
                                .browser
                                .cdp("Browser.updateTabGroup", params.clone(), None)
                                .await
                            {
                                warn!(
                                    %error,
                                    attempt,
                                    "tab group colour update raced the create"
                                );
                            }
                            group.group = live_created_group(ctx, &group.group).await?;
                            if group.group.color.eq_ignore_ascii_case(&color) {
                                applied = true;
                                break;
                            }
                            if attempt < 2 {
                                tokio::time::sleep(std::time::Duration::from_millis(
                                    250 * u64::from(attempt + 1),
                                ))
                                .await;
                            }
                        }
                        if !applied {
                            group.group = live_created_group(ctx, &group.group).await?;
                            response.text(format!(
                                "note: requested colour {color} was not applied; the group is {}.",
                                group.group.color
                            ));
                            warn!(
                                %color,
                                actual = %group.group.color,
                                "tab group kept its auto-assigned colour"
                            );
                        }
                    }
                }
                let resolved = with_pages(ctx, group.group).await?;
                text_result(
                    format!("grouped into {}", format_group(&resolved)),
                    Some(json!({ "group": resolved })),
                )
            }
            TabGroupsAction::Update => {
                let Some(group_id) = args.group_id else {
                    return Ok(Some(error_result(
                        "tab_groups update: groupId is required.",
                    )));
                };
                if args.title.is_none() && args.color.is_none() && args.collapsed.is_none() {
                    return Ok(Some(error_result(
                        "tab_groups update: provide at least one of title, color, or collapsed.",
                    )));
                }
                let mut params = json!({ "groupId": group_id });
                if let Value::Object(object) = &mut params {
                    if let Some(title) = args.title {
                        object.insert("title".to_string(), Value::String(title));
                    }
                    if let Some(color) = args.color {
                        object.insert(
                            "color".to_string(),
                            Value::String(
                                serde_json::to_value(color)?
                                    .as_str()
                                    .unwrap_or_default()
                                    .to_string(),
                            ),
                        );
                    }
                    if let Some(collapsed) = args.collapsed {
                        object.insert("collapsed".to_string(), Value::Bool(collapsed));
                    }
                }
                let group: GroupResult = serde_json::from_value(
                    ctx.browser
                        .cdp("Browser.updateTabGroup", params, None)
                        .await?,
                )?;
                let resolved = with_pages(ctx, group.group).await?;
                text_result(
                    format!("updated {}", format_group(&resolved)),
                    Some(json!({ "group": resolved })),
                )
            }
            TabGroupsAction::Ungroup => {
                let Some(page_ids) = args.pages.as_deref().filter(|pages| !pages.is_empty()) else {
                    return Ok(Some(error_result("tab_groups ungroup: pages is required.")));
                };
                let tab_ids = to_tab_ids(ctx, page_ids).await?;
                ctx.browser
                    .cdp(
                        "Browser.removeTabsFromGroup",
                        json!({ "tabIds": tab_ids }),
                        None,
                    )
                    .await?;
                text_result(
                    format!("ungrouped {} page(s)", page_ids.len()),
                    Some(json!({ "pageIds": page_ids, "count": page_ids.len() })),
                )
            }
            TabGroupsAction::Close => {
                let Some(group_id) = args.group_id else {
                    return Ok(Some(error_result("tab_groups close: groupId is required.")));
                };
                // Chromium destroys a group with its last tab, and closing its pages is
                // the last step of a finished task. Closing the group afterwards must
                // read as success, not as a failure the agent has to interpret.
                let listed = ctx
                    .browser
                    .cdp("Browser.getTabGroups", json!({}), None)
                    .await;
                let present = match listed {
                    Ok(value) => serde_json::from_value::<GroupsResult>(value)
                        .ok()
                        .map(|groups| groups.groups.iter().any(|group| group.group_id == group_id)),
                    // An unreadable listing cannot prove the group is gone; try the
                    // native close and let its answer decide.
                    Err(_) => None,
                };
                if present == Some(false) {
                    return Ok(Some(already_closed(&group_id)));
                }
                match ctx
                    .browser
                    .cdp(
                        "Browser.closeTabGroup",
                        json!({ "groupId": group_id }),
                        None,
                    )
                    .await
                {
                    Ok(_) => text_result(
                        format!("closed tab group {group_id} and all its tabs"),
                        Some(json!({ "groupId": group_id })),
                    ),
                    Err(error) if group_is_gone(&error) => already_closed(&group_id),
                    Err(error) => return Err(error.into()),
                }
            }
        };
        Ok(Some(result))
    })
}

async fn to_tab_ids(ctx: &ToolCtx, page_ids: &[u32]) -> ToolExecResult<Vec<i64>> {
    // Page ids are only as stable as the last listing. Resolve from a fresh one first,
    // rather than trusting a registry entry that can still hold a replaced tab id.
    let listing = ctx.browser.list_pages().await?;
    let mut resolved = HashMap::new();
    for page_id in page_ids {
        if let Some(page) = listing.pages.iter().find(|page| page.page_id.0 == *page_id) {
            resolved.insert(*page_id, page.tab_id.0);
        }
    }
    // A page the listing lacks can still be admitted by the view (its incarnation may
    // have been reconciled into the registry after that listing). Admit it once, then
    // retry the listing once before answering unknown.
    let missing = page_ids
        .iter()
        .copied()
        .filter(|id| !resolved.contains_key(id))
        .collect::<Vec<_>>();
    for page_id in missing {
        if let Ok(info) = ctx.browser.page(PageId(page_id)).await {
            resolved.insert(page_id, info.tab_id.0);
        }
    }
    if page_ids.iter().any(|id| !resolved.contains_key(id)) {
        let refreshed = ctx.browser.list_pages().await?;
        let refreshed_ids = refreshed
            .pages
            .iter()
            .map(|page| (page.page_id.0, page.tab_id.0))
            .collect::<HashMap<_, _>>();
        for page_id in page_ids {
            if resolved.contains_key(page_id) {
                continue;
            }
            match refreshed_ids.get(page_id) {
                Some(tab_id) => {
                    resolved.insert(*page_id, *tab_id);
                }
                None => return Err(CoreError::UnknownPage(PageId(*page_id)).into()),
            }
        }
    }
    Ok(page_ids
        .iter()
        .filter_map(|page_id| resolved.get(page_id).copied())
        .collect())
}

/// The group a native create actually produced, read back once from the live listing.
///
/// A returned id can name a group the browser has already replaced, so an id that is
/// still listed is used as-is and one that is gone is found by its unique title and
/// member tabs. Nothing here creates a group: a reply that cannot be re-resolved keeps
/// the created id rather than minting a second group for one call.
async fn live_created_group(ctx: &ToolCtx, created: &TabGroupInfo) -> ToolExecResult<TabGroupInfo> {
    let Ok(value) = ctx
        .browser
        .cdp("Browser.getTabGroups", json!({}), None)
        .await
    else {
        return Ok(created.clone());
    };
    let Ok(groups) = serde_json::from_value::<GroupsResult>(value) else {
        return Ok(created.clone());
    };
    if let Some(group) = groups
        .groups
        .iter()
        .find(|group| group.group_id == created.group_id)
    {
        return Ok(group.clone());
    }
    Ok(resolve_live_group(&groups.groups, created)
        .cloned()
        .unwrap_or_else(|| created.clone()))
}

/// The one live group that is the create's group: same title and every member tab.
///
/// A unique match only. Two groups sharing the title say nothing about which one this
/// call made, and adopting the wrong one would move the caller's pages into another
/// task's group; an unnamed or memberless create can never be re-resolved at all.
fn resolve_live_group<'a>(
    groups: &'a [TabGroupInfo],
    created: &TabGroupInfo,
) -> Option<&'a TabGroupInfo> {
    if created.title.is_empty() || created.tab_ids.is_empty() {
        return None;
    }
    let mut candidates = groups.iter().filter(|group| {
        group.title == created.title
            && created
                .tab_ids
                .iter()
                .all(|tab_id| group.tab_ids.contains(tab_id))
    });
    let live = candidates.next()?;
    candidates.next().is_none().then_some(live)
}

fn already_closed(group_id: &str) -> ToolResult {
    text_result(
        format!("group {group_id} is already closed"),
        Some(json!({ "groupId": group_id, "alreadyClosed": true })),
    )
}

/// Whether a failed native group call means the group no longer exists.
fn group_is_gone(error: &CoreError) -> bool {
    match error {
        CoreError::Target(TargetError::GroupOutOfScope(_)) => true,
        other => {
            let message = other.to_string().to_ascii_lowercase();
            message.contains("group_out_of_scope")
                || message.contains("tab group not found")
                || message.contains("group not found")
        }
    }
}

async fn with_pages(ctx: &ToolCtx, group: TabGroupInfo) -> ToolExecResult<TabGroupWithPages> {
    let tab_ids = group.tab_ids.iter().copied().map(TabId).collect::<Vec<_>>();
    let resolved = ctx.browser.resolve_tab_ids(&tab_ids).await?;
    let page_ids = group
        .tab_ids
        .iter()
        .filter_map(|tab_id| resolved.get(&TabId(*tab_id)).map(|page_id| page_id.0))
        .collect::<Vec<_>>();
    Ok(TabGroupWithPages {
        group_id: group.group_id,
        window_id: group.window_id,
        title: group.title,
        color: group.color,
        collapsed: group.collapsed,
        page_ids,
    })
}

fn format_group(group: &TabGroupWithPages) -> String {
    let collapsed = if group.collapsed { " [COLLAPSED]" } else { "" };
    let pages = if group.page_ids.is_empty() {
        "(none)".to_string()
    } else {
        group
            .page_ids
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    };
    // The window sits between the flags and the members so the page list stays the
    // last thing on the line (readers parse it to end-of-line).
    format!(
        "[{}] \"{}\" ({}){collapsed} window {} pages: {pages}",
        group.group_id,
        if group.title.is_empty() {
            "(unnamed)"
        } else {
            &group.title
        },
        group.color,
        group.window_id
    )
}

#[cfg(test)]
mod tests {
    use super::{TabGroupWithPages, format_group, group_is_gone, resolve_live_group};
    use browseros_cdp::browser::TabGroupInfo;
    use browseros_core::{CoreError, TargetError};

    fn group(id: &str, title: &str, tabs: &[i64]) -> TabGroupInfo {
        TabGroupInfo {
            group_id: id.to_string(),
            window_id: 1,
            title: title.to_string(),
            color: "blue".to_string(),
            collapsed: false,
            tab_ids: tabs.to_vec(),
        }
    }

    /// The id a create returned can be gone a moment later while its group lives on.
    /// A unique title plus every member tab finds it without creating a second group.
    #[test]
    fn a_vanished_created_group_is_re_resolved_by_its_unique_title_and_members() {
        let created = group("group-1", "codex/task", &[12, 13]);
        let live = [
            group("group-2", "codex/task", &[12, 13, 14]),
            group("group-3", "other", &[12, 13]),
        ];
        let resolved = resolve_live_group(&live, &created)
            .unwrap_or_else(|| panic!("the live group holds every member the create reported"));
        assert_eq!(resolved.group_id, "group-2");
    }

    /// Two groups with the same title prove nothing about which one this call made,
    /// so the create's own id is kept rather than guessing at another task's group.
    #[test]
    fn an_ambiguous_title_keeps_the_created_id() {
        let created = group("group-1", "codex/task", &[12]);
        let live = [
            group("group-2", "codex/task", &[12]),
            group("group-3", "codex/task", &[12, 13]),
        ];
        assert!(resolve_live_group(&live, &created).is_none());
    }

    /// An unnamed or memberless create cannot be re-resolved at all; guessing would
    /// put the caller's pages in a group it never asked for.
    #[test]
    fn an_unnamed_or_memberless_create_is_not_re_resolved() {
        let unnamed = group("group-1", "", &[12]);
        let memberless = group("group-1", "codex/task", &[]);
        let live = [
            group("group-2", "", &[12]),
            group("group-3", "codex/task", &[12]),
        ];
        assert!(resolve_live_group(&live, &unnamed).is_none());
        assert!(resolve_live_group(&live, &memberless).is_none());
    }

    /// The group line keeps the member list last: contract readers parse it to
    /// end-of-line, so the window is stated before it, not after.
    #[test]
    fn the_group_line_states_the_window_before_the_member_list() {
        let line = format_group(&TabGroupWithPages {
            group_id: "group-1".to_string(),
            window_id: 2,
            title: "codex/task".to_string(),
            color: "blue".to_string(),
            collapsed: false,
            page_ids: vec![7, 8],
        });
        assert_eq!(line, "[group-1] \"codex/task\" (blue) window 2 pages: 7, 8");
        assert!(line.contains("window 2 pages: 7, 8"), "{line}");
    }

    /// A group closed by its last tab is answered as success, not as an error the
    /// agent has to interpret at the end of a finished task.
    #[test]
    fn a_group_out_of_scope_counts_as_already_closed() {
        let gone = CoreError::Target(TargetError::GroupOutOfScope("group-1".to_string()));
        assert!(group_is_gone(&gone));
        assert!(group_is_gone(&CoreError::Message(
            "tab group not found".to_string()
        )));
        assert!(!group_is_gone(&CoreError::Message(
            "target_scope_unsupported".to_string()
        )));
    }
}
