use gpui::{Action, App, KeyBinding, KeyBindingContextPredicate};

pub const OFF_THE_MAC: bool = cfg!(not(any(
    target_os = "macos",
    test,
    feature = "test-support"
)));

pub const MODIFIERS: [&str; 4] = ["ctrl-", "alt-", "shift-", "cmd-"];

pub fn held(key: &str) -> ([bool; 4], &str) {
    let mut rest = key;
    let held = MODIFIERS.map(|modifier| match rest.strip_prefix(modifier) {
        Some(after) => {
            rest = after;
            true
        }
        None => false,
    });
    (held, rest)
}

pub fn written(held: [bool; 4], key: &str) -> String {
    let modifiers = MODIFIERS.iter().zip(held).filter(|&(_, held)| held);
    modifiers.map(|(modifier, _)| *modifier).collect::<String>() + key
}

pub fn view_binding_on(
    key: &str,
    action: Box<dyn Action>,
    context: &str,
    off_the_mac: bool,
    cx: &App,
) -> KeyBinding {
    let ([ctrl, alt, shift, cmd], rest) = held(key);
    let pressed = match off_the_mac {
        true => written([cmd, ctrl || alt, shift, false], rest),
        false => key.to_string(),
    };
    let context = KeyBindingContextPredicate::parse(context)
        .ok()
        .map(std::rc::Rc::new);
    KeyBinding::load(&pressed, action, context, false, None, cx).expect("a valid key")
}
