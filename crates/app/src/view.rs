//! Hot-patch entry. Screen bodies live under `ui/`.

use rune::{Cx, El};

use crate::State;
use crate::ui::chrome;

pub fn view(state: &State, cx: &mut Cx<State>) -> El {
    chrome::root(state, cx)
}
