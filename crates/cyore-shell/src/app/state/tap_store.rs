//! App Store tap handling.
use crate::store::{self, StoreTarget, StoreView};

use super::cmd::{Cmd, Outcome};
use super::App;

impl App {
    pub(super) fn on_store_tap(&mut self, t: StoreTarget, out: &mut Outcome) {
        let st = &mut self.model.store;
        match t {
            StoreTarget::DismissError => st.error = None,
            StoreTarget::Browse => {
                st.view = StoreView::Browse;
                self.scroll = 0;
                self.content_hits.clear();
            }
            StoreTarget::Role(i) => {
                st.view = StoreView::Role(i);
                self.scroll = 0;
                self.content_hits.clear();
            }
            StoreTarget::PickDefault(i) => {
                if let (StoreView::Role(ri), Some(e)) = (st.view, st.entries.get(i)) {
                    if let Some(role) = cyore_proto::DEFAULT_ROLES.get(ri) {
                        out.cmd(Cmd::DefaultApp {
                            role: role.to_string(),
                            app: e.id.clone(),
                        });
                    }
                }
            }
            StoreTarget::Install(i) => {
                let Some(e) = st.entries.get(i).cloned() else {
                    return;
                };
                if st.busy.is_some() {
                    return;
                }
                if let Some(why) = st.space_problem(&e) {
                    // nothing is sent: explain it here, nothing changes
                    st.error = Some(format!("{}: {why}", e.name));
                    return;
                }
                st.error = None;
                st.busy = Some(store::Busy {
                    op: "install".into(),
                    id: e.id.clone(),
                    percent: 0,
                    text: "Starting the installation".into(),
                });
                out.cmd(Cmd::PkgInstall(e.id));
            }
            StoreTarget::Remove(i) => {
                let Some(e) = st.entries.get(i).cloned() else {
                    return;
                };
                if st.busy.is_some() || e.system {
                    return;
                }
                if st.armed != Some(i) {
                    st.armed = Some(i);
                    return;
                }
                st.armed = None;
                st.error = None;
                st.busy = Some(store::Busy {
                    op: "remove".into(),
                    id: e.id.clone(),
                    percent: 0,
                    text: "Starting the removal".into(),
                });
                out.cmd(Cmd::PkgRemove(e.id));
            }
        }
    }
}
