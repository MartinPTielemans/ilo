#include "browser_core/dialog_keys.h"

#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <map>
#include <memory>
#include <string>

#include "base/functional/bind.h"
#include "base/location.h"
#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "base/no_destructor.h"
#include "base/scoped_observation.h"
#include "base/task/single_thread_task_runner.h"
#include "browser_core/dialog_take_back_rule.h"
#include "browser_core/platform/keyboard.h"
#include "browser_core/tab.h"
#include "browser_core/window.h"
#include "build/build_config.h"
#include "chrome/browser/ui/tabs/public/tab_dialog_manager.h"
#include "components/input/native_web_keyboard_event.h"
#include "content/public/browser/keyboard_event_processing_result.h"
#include "content/public/browser/web_contents.h"
#include "content/public/browser/web_contents_delegate.h"
#include "third_party/blink/public/common/input/web_input_event.h"
#include "ui/base/accelerators/accelerator.h"
#include "ui/base/mojom/ui_base_types.mojom-shared.h"
#include "ui/events/event.h"
#include "ui/events/event_handler.h"
#include "ui/events/keycodes/keyboard_codes.h"
#include "ui/gfx/native_ui_types.h"
#include "ui/views/focus/focus_manager.h"
#include "ui/views/view.h"
#include "ui/views/widget/widget.h"
#include "ui/views/widget/widget_delegate.h"
#include "ui/views/widget/widget_observer.h"

#if !BUILDFLAG(IS_MAC)
#include "ui/aura/window.h"
#endif

namespace browser_core::dialog_keys {
namespace {

class DialogKeys;

bool Driven() {
  static const bool driven = getenv("BROWSER_DRIVE") != nullptr;
  return driven;
}

const input::NativeWebKeyboardEvent* g_asking = nullptr;

constinit dialog_take_back_rule::Turns g_turns;

std::string Chord(bool control, bool alt, bool shift, bool command, int code) {
  char text[64];
  snprintf(text, sizeof(text), "%s%s%s%skey 0x%x", control ? "ctrl-" : "", alt ? "alt-" : "",
           shift ? "shift-" : "", command ? "cmd-" : "", static_cast<unsigned>(code));
  return text;
}

std::map<views::Widget*, std::unique_ptr<DialogKeys>>& Watched() {
  static base::NoDestructor<std::map<views::Widget*, std::unique_ptr<DialogKeys>>> watched;
  return *watched;
}

content::WebContents* ShownPage(views::Widget* window) {
  for (Window* each : Window::All()) {
    if (each->widget() == window) {
      return Tab::FromId(each->selected());
    }
  }
  return nullptr;
}

class DialogKeys : public ui::EventHandler, public views::WidgetObserver {
 public:
  DialogKeys(views::Widget* dialog, views::Widget* window) : dialog_(dialog), window_(window) {
    dialog->GetRootView()->AddPreTargetHandler(this);
    dialog->GetRootView()->AddPostTargetHandler(this);
    observation_.Observe(dialog);
#if BUILDFLAG(IS_MAC)
    unheard_ = std::make_unique<platform::UnheardKeys>(
        dialog->GetNativeWindow(),
        base::BindRepeating(&DialogKeys::Unheard, base::Unretained(this)));
#endif
  }
  DialogKeys(const DialogKeys&) = delete;
  DialogKeys& operator=(const DialogKeys&) = delete;
  ~DialogKeys() override {
    if (views::View* root = dialog_->GetRootView()) {
      root->RemovePreTargetHandler(this);
      root->RemovePostTargetHandler(this);
    }
  }

  void OnKeyEvent(ui::KeyEvent* event) override {
#if BUILDFLAG(IS_MAC)
    unheard_->Heard();
#endif
    if (Driven() && event->phase() == ui::EP_PRETARGET &&
        (event->flags() & (ui::EF_CONTROL_DOWN | ui::EF_COMMAND_DOWN))) {
      fprintf(stderr, "browser: tab dialog's handler heard %s %s%s\n",
              Chord(event->IsControlDown(), event->IsAltDown(), event->IsShiftDown(),
                    event->IsCommandDown(), event->key_code())
                  .c_str(),
              event->type() == ui::EventType::kKeyPressed ? "going down" : "going up",
              event->is_char() ? ", as text" : "");
    }
    if (event->type() != ui::EventType::kKeyPressed) {
      return;
    }
    std::unique_ptr<ui::KeyEvent> pressed;
#if BUILDFLAG(IS_MAC)
    if (event->is_char()) {
      pressed = platform::KeyBehindCharacter(*event);
    }
#endif
    const ui::KeyEvent& down = pressed ? *pressed : *event;
    const bool before = event->phase() == ui::EP_PRETARGET;
    if (down.is_char()) {
      LetGo(before, down, "a char");
      return;
    }
    if (DialogKeeps(down)) {
      LetGo(before, down, "the dialog keeps it");
      return;
    }
    if (!before && event->handled()) {
      return;
    }
    content::WebContents* page = ShownPage(window_);
    if (!page || !page->GetDelegate()) {
      LetGo(before, down, "no shown page");
      return;
    }
    const input::NativeWebKeyboardEvent key(down);
    if (before) {
      g_asking = &key;
      const content::KeyboardEventProcessingResult result =
          page->GetDelegate()->PreHandleKeyboardEvent(page, key);
      KeyGate(key, Answer(result));
      g_asking = nullptr;
      if (!LeftToDialog(result)) {
        event->StopPropagation();
      }
      return;
    }
    if (page->GetDelegate()->HandleKeyboardEvent(page, key)) {
      event->StopPropagation();
    }
  }

  void OnMouseEvent(ui::MouseEvent* event) override {
    if (event->type() == ui::EventType::kMousePressed && event->phase() == ui::EP_PRETARGET) {
      Window::DialogPressed(window_, dialog_);
    }
  }
  void OnTouchEvent(ui::TouchEvent* event) override {
    if (event->type() == ui::EventType::kTouchPressed && event->phase() == ui::EP_PRETARGET) {
      Window::DialogPressed(window_, dialog_);
    }
  }

  void PageFocused(content::WebContents* page, uint64_t turn) {
    tabs::TabDialogManager* dialogs = Window::DialogsOf(page);
    if (!dialog_->IsVisible() || ShownPage(window_) != page || !dialogs ||
        !dialogs->IsDialogManaged(dialog_)) {
      return;
    }
    base::SingleThreadTaskRunner::GetCurrentDefault()->PostTask(
        FROM_HERE,
        base::BindOnce(
            [](base::WeakPtr<views::Widget> dialog, base::WeakPtr<views::Widget> window,
               uint64_t turn) {
              if (!dialog || !window || dialog->IsClosed() || !dialog->IsVisible() ||
                  !window->IsActive()) {
                return;
              }
              if (!g_turns.Holds(turn)) {
                fprintf(stderr,
                        "browser: tab dialog left the keyboard to a page focused since\n");
                return;
              }
              if (views::WidgetDelegate* delegate = dialog->widget_delegate()) {
                if (views::View* first = delegate->GetInitiallyFocusedView()) {
                  first->RequestFocus();
                }
              }
              dialog->Activate();
              fprintf(stderr, "browser: tab dialog took the keyboard back\n");
            },
            dialog_->GetWeakPtr(), window_->GetWeakPtr(), turn));
  }

#if !BUILDFLAG(IS_MAC)
  void PageViewFocused(gfx::NativeView view, uint64_t turn) {
    content::WebContents* page = ShownPage(window_);
    if (!page || !view) {
      return;
    }
    gfx::NativeView page_view = page->GetNativeView();
    if (page_view->Contains(view) || view->Contains(page_view)) {
      PageFocused(page, turn);
    }
  }
#endif

  void OnWidgetDestroying(views::Widget* widget) override {
    Watched().erase(widget);
  }

 private:
#if BUILDFLAG(IS_MAC)
  void Unheard(const ui::KeyEvent& down) {
    if (Driven()) {
      fprintf(stderr, "browser: tab dialog's handler never heard %s going down\n",
              Chord(down.IsControlDown(), down.IsAltDown(), down.IsShiftDown(),
                    down.IsCommandDown(), down.key_code())
                  .c_str());
    }
    if (DialogKeeps(down)) {
      LetGo(true, down, "the dialog keeps it");
      return;
    }
    content::WebContents* page = ShownPage(window_);
    if (!page || !page->GetDelegate()) {
      LetGo(true, down, "no shown page");
      return;
    }
    const input::NativeWebKeyboardEvent key(down);
    g_asking = &key;
    const content::KeyboardEventProcessingResult result =
        page->GetDelegate()->PreHandleKeyboardEvent(page, key);
    KeyGate(key, Answer(result));
    g_asking = nullptr;
    if (!LeftToDialog(result)) {
      return;
    }
    page->GetDelegate()->HandleKeyboardEvent(page, key);
  }
#endif

  static const char* Answer(content::KeyboardEventProcessingResult result) {
    return result == content::KeyboardEventProcessingResult::HANDLED ? "asked: handled"
           : result == content::KeyboardEventProcessingResult::NOT_HANDLED
               ? "asked: not handled"
           : result == content::KeyboardEventProcessingResult::NOT_HANDLED_IS_SHORTCUT
               ? "asked: not handled, a shortcut"
               : "asked: another answer";
  }

  static bool LeftToDialog(content::KeyboardEventProcessingResult result) {
    return result == content::KeyboardEventProcessingResult::NOT_HANDLED ||
           result == content::KeyboardEventProcessingResult::NOT_HANDLED_IS_SHORTCUT;
  }

  static void LetGo(bool before, const ui::KeyEvent& key, const char* why) {
    if (!before || !(key.flags() & (ui::EF_CONTROL_DOWN | ui::EF_COMMAND_DOWN))) {
      return;
    }
    fprintf(stderr, "browser: tab dialog let %s%s%s%skey 0x%x go: %s\n",
            key.IsControlDown() ? "ctrl-" : "", key.IsAltDown() ? "alt-" : "",
            key.IsShiftDown() ? "shift-" : "", key.IsCommandDown() ? "cmd-" : "",
            static_cast<unsigned>(key.key_code()), why);
  }

  bool DialogKeeps(const ui::KeyEvent& event) const {
    switch (event.key_code()) {
      case ui::VKEY_RETURN:
      case ui::VKEY_ESCAPE:
      case ui::VKEY_TAB:
        return true;
      default:
        break;
    }
    views::FocusManager* focus = dialog_->GetFocusManager();
    return focus && focus->IsAcceleratorRegistered(ui::Accelerator(event));
  }

  const raw_ptr<views::Widget> dialog_;
  const raw_ptr<views::Widget> window_;
#if BUILDFLAG(IS_MAC)
  std::unique_ptr<platform::UnheardKeys> unheard_;
#endif
  base::ScopedObservation<views::Widget, views::WidgetObserver> observation_{this};
};

}

void KeyGate(const input::NativeWebKeyboardEvent& key, const char* why) {
  const int held = key.GetModifiers();
  if (!Driven() || &key != g_asking ||
      !(held & (blink::WebInputEvent::kControlKey | blink::WebInputEvent::kMetaKey))) {
    return;
  }
  fprintf(stderr, "browser: tab dialog's %s, type %d: %s\n",
          Chord(held & blink::WebInputEvent::kControlKey, held & blink::WebInputEvent::kAltKey,
                held & blink::WebInputEvent::kShiftKey, held & blink::WebInputEvent::kMetaKey,
                key.windows_key_code)
              .c_str(),
          static_cast<int>(key.GetType()), why);
}

void PageFocused(content::WebContents* page) {
  const uint64_t turn = g_turns.Took();
  for (auto& watched : Watched()) {
    watched.second->PageFocused(page, turn);
  }
}

#if !BUILDFLAG(IS_MAC)
void PageViewFocused(gfx::NativeView view) {
  const uint64_t turn = g_turns.Took();
  for (auto& watched : Watched()) {
    watched.second->PageViewFocused(view, turn);
  }
}
#endif

void Watch(views::Widget* window) {
  if (!window) {
    return;
  }
  for (views::Widget* dialog : views::Widget::GetAllOwnedWidgets(window->GetNativeView())) {
    if (dialog == window || Watched().contains(dialog) || !dialog->GetRootView() ||
        !dialog->widget_delegate() ||
        dialog->widget_delegate()->GetModalType() != ui::mojom::ModalType::kChild) {
      continue;
    }
    Watched().emplace(dialog, std::make_unique<DialogKeys>(dialog, window));
    fprintf(stderr, "browser: tab dialog's keys heard\n");
  }
}

}
