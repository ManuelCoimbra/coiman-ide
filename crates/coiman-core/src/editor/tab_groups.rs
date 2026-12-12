//! Tab groups: tabs kept side by side under a name and a color, that fold into that name.
//!
//! Which group a tab is in is the document's own (`Document::tab_group`), so closing a tab
//! takes it out. The tabs of a group are always next to each other in the bar: every change
//! here leaves them so.

use serde::{Deserialize, Serialize};

use crate::editor::document::Document;
use crate::tx;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum GroupColor {
    #[default]
    Blue,
    Green,
    Yellow,
    Orange,
    Red,
    Purple,
    /// Also any color this version doesn't know, so a newer session still opens.
    #[serde(other)]
    Gray,
}

impl GroupColor {
    pub const ALL: [Self; 7] =
        [Self::Blue, Self::Green, Self::Yellow, Self::Orange, Self::Red, Self::Purple, Self::Gray];

    pub fn name(self) -> &'static str {
        match self {
            Self::Blue => tx!("Blue"),
            Self::Green => tx!("Green"),
            Self::Yellow => tx!("Yellow"),
            Self::Orange => tx!("Orange"),
            Self::Red => tx!("Red"),
            Self::Purple => tx!("Purple"),
            Self::Gray => tx!("Gray"),
        }
    }

    /// Mid tones, seen on dark and light themes alike.
    pub fn rgb(self) -> [u8; 3] {
        match self {
            Self::Blue => [0x4c, 0x8d, 0xf6],
            Self::Green => [0x3f, 0xa8, 0x5f],
            Self::Yellow => [0xd9, 0xa9, 0x1e],
            Self::Orange => [0xe0, 0x7b, 0x2e],
            Self::Red => [0xdc, 0x54, 0x54],
            Self::Purple => [0x9c, 0x6a, 0xde],
            Self::Gray => [0x8a, 0x93, 0xa0],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct TabGroup {
    pub id: u32,
    /// May be empty: the color alone tells it apart.
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub color: GroupColor,
    /// Folded into its name; only the tab in front stays in sight.
    #[serde(default)]
    pub collapsed: bool,
}

#[derive(Default, Debug)]
pub struct TabGroups {
    pub list: Vec<TabGroup>,
}

fn place(docs: &[Document], uid: u64) -> Option<usize> {
    docs.iter().position(|d| d.uid == uid)
}

/// Where a group's tabs are: the first and the one after the last.
pub fn span(docs: &[Document], id: u32) -> Option<std::ops::Range<usize>> {
    let first = docs.iter().position(|d| d.tab_group == Some(id))?;
    let last = docs.iter().rposition(|d| d.tab_group == Some(id))?;
    Some(first..last + 1)
}

impl TabGroups {
    pub fn get(&self, id: u32) -> Option<&TabGroup> {
        self.list.iter().find(|g| g.id == id)
    }

    pub fn get_mut(&mut self, id: u32) -> Option<&mut TabGroup> {
        self.list.iter_mut().find(|g| g.id == id)
    }

    fn collapsed(&self, id: u32) -> bool {
        self.get(id).is_some_and(|g| g.collapsed)
    }

    /// Whether a tab is out of sight: its group is folded and the tab isn't in front.
    pub fn hides(&self, doc: &Document, in_front: bool) -> bool {
        !in_front && doc.tab_group.is_some_and(|id| self.collapsed(id))
    }

    /// A new group with one tab in it. Its color is the first no other group has.
    pub fn create(&mut self, docs: &mut Vec<Document>, uid: u64, name: &str) -> Option<u32> {
        place(docs, uid)?;
        self.leave(docs, uid);
        let id = self.list.iter().map(|g| g.id).max().unwrap_or(0) + 1;
        let free = GroupColor::ALL.into_iter().find(|c| self.list.iter().all(|g| g.color != *c));
        let color = free.unwrap_or(GroupColor::ALL[id as usize % GroupColor::ALL.len()]);
        let at = place(docs, uid)?;
        docs[at].tab_group = Some(id);
        self.list.push(TabGroup { id, name: name.trim().to_owned(), color, collapsed: false });
        Some(id)
    }

    /// Puts a tab at the end of a group.
    pub fn add(&mut self, docs: &mut Vec<Document>, uid: u64, id: u32) {
        if self.get(id).is_none() || place(docs, uid).is_none_or(|i| docs[i].tab_group == Some(id)) {
            return;
        }
        self.leave(docs, uid);
        let (Some(from), Some(group)) = (place(docs, uid), span(docs, id)) else { return };
        let mut doc = docs.remove(from);
        doc.tab_group = Some(id);
        docs.insert(if from < group.end { group.end - 1 } else { group.end }, doc);
    }

    /// Takes a tab out of its group, to just after it. A group left empty goes away.
    pub fn leave(&mut self, docs: &mut Vec<Document>, uid: u64) {
        let Some(from) = place(docs, uid) else { return };
        let Some(id) = docs[from].tab_group else { return };
        let Some(group) = span(docs, id) else { return };
        let mut doc = docs.remove(from);
        doc.tab_group = None;
        docs.insert(group.end - 1, doc);
        self.drop_empty(docs);
    }

    /// Lets a group go: its tabs stay open, in no group.
    pub fn ungroup(&mut self, docs: &mut [Document], id: u32) {
        for doc in docs.iter_mut().filter(|d| d.tab_group == Some(id)) {
            doc.tab_group = None;
        }
        self.list.retain(|g| g.id != id);
    }

    pub fn drop_empty(&mut self, docs: &[Document]) {
        self.list.retain(|g| docs.iter().any(|d| d.tab_group == Some(g.id)));
    }

    /// Puts right what a session file may have wrong: tabs of groups that aren't there, and
    /// groups whose tabs aren't together.
    pub fn tidy(&mut self, docs: &mut [Document]) {
        for doc in docs.iter_mut() {
            doc.tab_group = doc.tab_group.filter(|id| self.get(*id).is_some());
        }
        self.drop_empty(docs);
        for id in self.list.iter().map(|g| g.id).collect::<Vec<_>>() {
            let Some(group) = span(docs, id) else { continue };
            if docs[group.clone()].iter().any(|d| d.tab_group != Some(id)) {
                // Stable: its own tabs first, what was among them after.
                docs[group].sort_by_key(|d| d.tab_group != Some(id));
            }
        }
    }

    /// A dragged tab passes its neighbor. Past a tab of an open group it goes in between that
    /// group's tabs, and so into the group; past the end of its own, out of it. A folded group,
    /// or one of a single tab, is passed whole. Says whether anything moved.
    pub fn step(&mut self, docs: &mut Vec<Document>, uid: u64, forward: bool) -> bool {
        let Some(from) = place(docs, uid) else { return false };
        let next = if forward { from + 1 } else { from.wrapping_sub(1) };
        let Some(neighbor) = docs.get(next).map(|d| d.tab_group) else { return false };
        let own = docs[from].tab_group;
        if own == neighbor {
            docs.swap(from, next);
            return true;
        }
        if let Some(id) = own
            && span(docs, id).is_some_and(|g| g.len() == 1)
        {
            return self.step_group(docs, id, forward);
        }
        let passed = neighbor.and_then(|id| span(docs, id).map(|g| (id, g)));
        let mut doc = docs.remove(from);
        let (group, to) = match passed {
            Some((id, g)) if g.len() > 1 && !self.collapsed(id) => (Some(id), next),
            Some((_, g)) => (None, if forward { g.end - 1 } else { g.start }),
            None => (None, next),
        };
        doc.tab_group = group;
        docs.insert(to, doc);
        true
    }

    /// A dragged group passes what is next to it: a tab, or another group whole.
    pub fn step_group(&mut self, docs: &mut [Document], id: u32, forward: bool) -> bool {
        let Some(own) = span(docs, id) else { return false };
        let next = if forward { own.end } else { own.start.wrapping_sub(1) };
        let Some(neighbor) = docs.get(next).map(|d| d.tab_group) else { return false };
        let passed = neighbor.and_then(|id| span(docs, id)).unwrap_or(next..next + 1);
        if forward {
            docs[own.start..passed.end].rotate_left(own.len());
        } else {
            docs[passed.start..own.end].rotate_right(own.len());
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tabs by number, as `1 2a 3a 4`: the letter is the group.
    fn bar(spec: &str) -> (Vec<Document>, TabGroups) {
        let mut groups = TabGroups::default();
        let docs = spec
            .split(' ')
            .map(|tab| {
                let (number, letter) = tab.split_at(1);
                let mut doc = Document::untitled(0);
                doc.uid = number.parse().unwrap();
                doc.tab_group = letter.bytes().next().map(|b| u32::from(b - b'a') + 1);
                if let Some(id) = doc.tab_group
                    && groups.get(id).is_none()
                {
                    groups.list.push(TabGroup { id, name: String::new(), color: GroupColor::Blue, collapsed: false });
                }
                doc
            })
            .collect();
        (docs, groups)
    }

    fn shown(docs: &[Document]) -> String {
        let letter = |id: u32| char::from(b'a' + id as u8 - 1).to_string();
        let tab = |d: &Document| format!("{}{}", d.uid, d.tab_group.map(letter).unwrap_or_default());
        docs.iter().map(tab).collect::<Vec<_>>().join(" ")
    }

    fn stepped(spec: &str, uid: u64, forward: bool) -> String {
        let (mut docs, mut groups) = bar(spec);
        groups.step(&mut docs, uid, forward);
        shown(&docs)
    }

    #[test]
    fn a_tab_joins_at_the_end_and_leaves_after_it() {
        let (mut docs, mut groups) = bar("1 2a 3a 4 5");
        groups.add(&mut docs, 1, 1);
        assert_eq!(shown(&docs), "2a 3a 1a 4 5");
        groups.add(&mut docs, 5, 1);
        assert_eq!(shown(&docs), "2a 3a 1a 5a 4");
        groups.leave(&mut docs, 2);
        assert_eq!(shown(&docs), "3a 1a 5a 2 4");
        groups.add(&mut docs, 2, 9);
        assert_eq!(shown(&docs), "3a 1a 5a 2 4", "there's no such group");
    }

    #[test]
    fn a_new_group_takes_a_free_color_and_an_empty_one_goes() {
        let (mut docs, mut groups) = bar("1 2 3");
        let a = groups.create(&mut docs, 1, " api ").unwrap();
        let b = groups.create(&mut docs, 2, "").unwrap();
        assert_eq!(groups.get(a).unwrap().name, "api");
        assert_ne!(groups.get(a).unwrap().color, groups.get(b).unwrap().color);
        // Its only tab goes to another: the first group is gone.
        groups.add(&mut docs, 1, b);
        assert!(groups.get(a).is_none());
        assert_eq!(shown(&docs), "2b 1b 3");
        groups.ungroup(&mut docs, b);
        assert_eq!(shown(&docs), "2 1 3");
        assert!(groups.list.is_empty());
    }

    #[test]
    fn a_dragged_tab_goes_in_and_out_of_groups() {
        assert_eq!(stepped("1 2", 1, true), "2 1");
        assert_eq!(stepped("1 2", 2, true), "1 2", "nothing past the last");
        assert_eq!(stepped("1 2", 1, false), "1 2", "nor before the first");
        assert_eq!(stepped("1 2a 3a", 1, true), "2a 1a 3a", "between two of a group is in it");
        assert_eq!(stepped("2a 3a 1", 1, false), "2a 1a 3a");
        assert_eq!(stepped("1a 2a 3", 2, true), "1a 3 2", "past the end is out of it");
        assert_eq!(stepped("3 1a 2a", 1, false), "1 3 2a");
        assert_eq!(stepped("1a 2a", 1, true), "2a 1a");
        assert_eq!(stepped("1a 2", 1, true), "2 1a", "a group of one goes with its tab");
        assert_eq!(stepped("1 2a", 1, true), "2a 1", "and can't be gone into");
        assert_eq!(stepped("1a 2a 3b 4b", 2, true), "1a 3b 2b 4b");
    }

    #[test]
    fn a_folded_group_is_passed_whole() {
        let (mut docs, mut groups) = bar("1 2a 3a 4a 5");
        groups.get_mut(1).unwrap().collapsed = true;
        assert!(groups.step(&mut docs, 1, true));
        assert_eq!(shown(&docs), "2a 3a 4a 1 5");
        assert!(groups.step(&mut docs, 1, false));
        assert_eq!(shown(&docs), "1 2a 3a 4a 5");
        assert!(groups.hides(&docs[1], false) && !groups.hides(&docs[1], true) && !groups.hides(&docs[0], false));
    }

    #[test]
    fn a_group_is_dragged_whole() {
        let (mut docs, mut groups) = bar("1a 2a 3 4b 5b");
        assert!(groups.step_group(&mut docs, 1, true));
        assert_eq!(shown(&docs), "3 1a 2a 4b 5b");
        assert!(groups.step_group(&mut docs, 1, true));
        assert_eq!(shown(&docs), "3 4b 5b 1a 2a");
        assert!(!groups.step_group(&mut docs, 1, true));
        assert!(groups.step_group(&mut docs, 1, false));
        assert_eq!(shown(&docs), "3 1a 2a 4b 5b");
    }

    #[test]
    fn a_wrong_session_is_put_right() {
        let (mut docs, mut groups) = bar("1a 2 3a 4b 5a");
        groups.list.retain(|g| g.id == 1);
        groups.list.push(TabGroup { id: 7, name: "gone".into(), color: GroupColor::Red, collapsed: false });
        groups.tidy(&mut docs);
        assert_eq!(shown(&docs), "1a 3a 5a 2 4");
        assert_eq!(groups.list.len(), 1);
    }

    #[test]
    fn a_color_not_known_here_is_gray() {
        let group: TabGroup = serde_json::from_str(r#"{"id":3,"color":"teal"}"#).unwrap();
        assert_eq!((group.color, group.name.as_str(), group.collapsed), (GroupColor::Gray, "", false));
    }
}
