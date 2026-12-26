//! 拆分、切换和合并窗格，以及窗格显示哪个文档：文档换上它在那个窗格里的视图状态。

use super::*;
use crate::{Document, DocumentId, Editor};

impl Editor {
    /// 让前台窗格显示第 `index` 个文档；下标越界时不处理。
    ///
    /// 光标和滚动位置接着它上次显示时的，不管那时在哪个窗格。
    pub fn activate(&mut self, index: usize) {
        let pane = self.panes.focused;
        let Some(doc) = self.documents.get_mut(index) else {
            return;
        };
        if self.active != Some(index) {
            if self.panes.showing(doc.id).is_none() {
                doc.claim_view(pane);
            } else {
                doc.show_in(pane);
            }
            self.active = Some(index);
        }
        self.touch_active();
    }

    /// 把当前文档记为刚用过（见 [`Self::recent`]）。
    pub fn touch_active(&mut self) {
        self.uses += 1;
        let uses = self.uses;
        if let Some(doc) = self.active_mut() {
            doc.used = uses;
        }
    }

    /// 打开着的全部文档，最近用过的在前；还没显示过的排在后面，后打开的在前。
    pub fn recent(&self) -> Vec<DocumentId> {
        let mut order: Vec<(u64, usize)> = (self.documents.iter().enumerate())
            .map(|(index, doc)| (doc.used, index))
            .collect();
        order.sort_unstable_by(|a, b| b.cmp(a));
        order
            .into_iter()
            .map(|(_, index)| self.documents[index].id)
            .collect()
    }

    /// 文档 `doc` 是否显示在某个窗格里。
    pub fn is_shown(&self, doc: DocumentId) -> bool {
        self.active().is_some_and(|d| d.id == doc) || self.panes.showing(doc).is_some()
    }

    /// 关掉不在任何窗格里显示的旧文档，最多留下 `keep` 个最近用过的，返回关掉的文档。
    ///
    /// 只关掉重新打开后内容不变的：有未保存修改、与磁盘冲突、磁盘上已删除，或用户设过只读、
    /// 编码的，以及 `busy` 指出的都留着，不计入 `keep`。没有写过字的未命名文档一律关掉。
    pub fn release_old(&mut self, keep: usize, busy: impl Fn(&Document) -> bool) -> Vec<Document> {
        let mut kept = 0;
        let mut old = Vec::new();
        for id in self.recent() {
            let Some(doc) = self.document(id).filter(|_| !self.is_shown(id)) else {
                continue;
            };
            if busy(doc) || !doc.is_disposable() {
                continue;
            }
            if doc.is_blank_draft() || kept == keep {
                old.push(id);
            } else {
                kept += 1;
            }
        }
        (old.into_iter())
            .filter_map(|id| self.close(self.index_of(id)?))
            .collect()
    }

    /// 返回窗格 `pane` 显示的文档。
    pub fn pane_doc(&self, pane: PaneId) -> Option<DocumentId> {
        if pane == self.panes.focused {
            return self.active().map(|d| d.id);
        }
        self.panes.other(pane)?.doc
    }

    /// 把前台窗格按 `axis` 拆开，新窗格在后（右边或下边），显示当前文档，光标和滚动位置相同，
    /// 并成为前台。没有当前文档时不拆，返回 `None`。
    pub fn split(&mut self, axis: Axis) -> Option<PaneId> {
        let doc = self.active()?.id;
        self.split_with(axis, false, doc, self.panes.focused)
    }

    /// 把前台窗格按 `axis` 拆开，新窗格在后（`before` 为真时在前），显示文档 `doc`，光标和
    /// 滚动位置取它在窗格 `from` 里的，并成为前台。`doc` 不存在时不拆，返回 `None`。
    pub fn split_with(
        &mut self,
        axis: Axis,
        before: bool,
        doc: DocumentId,
        from: PaneId,
    ) -> Option<PaneId> {
        let index = self.index_of(doc)?;
        let new = self.panes.allocate();
        let focused = self.panes.focused;
        self.panes.tree.split(focused, axis, new, before);
        self.documents[index].copy_view(from, new);
        self.panes.others.push(Pane {
            id: new,
            doc: Some(doc),
        });
        self.focus_pane(new);
        self.touch_active();
        Some(new)
    }

    /// 把前台窗格换成 `pane`；`pane` 已在前台或不存在时返回 `false`。
    pub fn focus_pane(&mut self, pane: PaneId) -> bool {
        let Some(at) = self.panes.others.iter().position(|p| p.id == pane) else {
            return false;
        };
        let leaving = Pane {
            id: self.panes.focused,
            doc: self.active().map(|d| d.id),
        };
        let entering = std::mem::replace(&mut self.panes.others[at], leaving);
        self.enter(entering);
        true
    }

    /// 让窗格 `entering` 到前台，它的文档换上在这个窗格里的视图状态。
    fn enter(&mut self, entering: Pane) {
        self.panes.focused = entering.id;
        self.active = entering.doc.and_then(|id| self.index_of(id));
        if let Some(doc) = self.active_mut() {
            doc.show_in(entering.id);
        }
    }

    /// 去掉窗格 `pane`，它显示的文档留在后台；它在前台时，前台换成它后面的窗格（没有时换成
    /// 前面的）。只有一个窗格或 `pane` 不存在时返回 `false`。
    pub fn close_pane(&mut self, pane: PaneId) -> bool {
        if !self.panes.is_split() {
            return false;
        }
        if pane == self.panes.focused {
            let order = self.panes.tree.panes();
            let at = order.iter().position(|p| *p == pane).unwrap_or(0);
            let next = order.get(at + 1).or(order.get(at.wrapping_sub(1))).copied();
            if !next.is_some_and(|next| self.focus_pane(next)) {
                return false;
            }
        }
        let Some(at) = self.panes.others.iter().position(|p| p.id == pane) else {
            return false;
        };
        self.panes.others.remove(at);
        self.panes.tree.remove(pane);
        for doc in &mut self.documents {
            doc.forget_view(pane);
        }
        true
    }

    /// 只留下前台窗格，其他窗格的文档留在后台。
    pub fn unsplit(&mut self) {
        while let Some(pane) = self.panes.others.first().map(|p| p.id) {
            self.close_pane(pane);
        }
    }

    /// 按窗格树和各窗格显示的文档恢复拆分，第一个窗格成为前台；文档已关闭的窗格不恢复。
    pub fn restore_panes(&mut self, mut tree: Node, mut panes: Vec<Pane>) {
        let ids = tree.panes();
        panes.retain(|p| {
            ids.contains(&p.id) && p.doc.is_some_and(|doc| self.index_of(doc).is_some())
        });
        for id in &ids {
            if !panes.iter().any(|p| p.id == *id) {
                tree.remove(*id);
            }
        }
        let first = tree.panes().first().copied();
        let Some(at) = panes.iter().position(|p| Some(p.id) == first) else {
            return;
        };
        let entering = panes.remove(at);
        self.panes.next = ids.iter().map(|p| p.0 + 1).max().unwrap_or(1);
        self.panes.tree = tree;
        self.panes.others = panes;
        self.enter(entering);
    }
}
