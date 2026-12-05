#include "browser_core/held_keys.h"

#include <cstdint>
#include <cstdio>
#include <optional>
#include <set>
#include <string>
#include <utility>
#include <vector>

#include "base/functional/bind.h"
#include "base/no_destructor.h"
#include "base/scoped_observation.h"
#include "base/task/single_thread_task_runner.h"
#include "base/time/time.h"
#include "base/timer/timer.h"
#include "browser_core/host.h"
#include "browser_core/page_answer_rule.h"
#include "browser_core/tab.h"
#include "build/build_config.h"
#include "components/input/native_web_keyboard_event.h"
#include "content/public/browser/render_frame_host.h"
#include "content/public/browser/render_widget_host.h"
#include "content/public/browser/render_widget_host_observer.h"
#include "content/public/browser/web_contents.h"
#include "third_party/blink/public/common/input/web_input_event.h"
#include "third_party/blink/public/common/input/web_keyboard_event.h"
#include "third_party/blink/public/mojom/input/input_event_result.mojom-shared.h"

#if BUILDFLAG(IS_LINUX)
#include "browser_core/platform/linux/wayland.h"
#include "browser_core/window.h"
#endif

namespace browser_core::held_keys {

namespace {

constexpr base::TimeDelta kHoldFor = base::Seconds(1);

struct Key {
  base::TimeTicks time;
  int code = 0;

  bool Is(const blink::WebInputEvent& event) const {
    return event.GetType() == blink::WebInputEvent::Type::kRawKeyDown &&
           event.TimeStamp() == time &&
           static_cast<const blink::WebKeyboardEvent&>(event).dom_code == code;
  }
};

void Unclaimed();
void Heard(const blink::WebInputEvent& event);

page_answer_rule::Key KeyOf(const blink::WebInputEvent& event) {
  return {.time = event.TimeStamp(),
          .code = static_cast<const blink::WebKeyboardEvent&>(event).dom_code};
}

class Answer : public content::RenderWidgetHost::InputEventObserver,
               public content::RenderWidgetHostObserver {
 public:
  void Await(content::RenderWidgetHost* widget, Key key) {
    Forget();
    key_ = key;
    if (widget) {
      acks_.Observe(widget);
      gone_.Observe(widget);
    }
  }

  void Forget() {
    acks_.Reset();
    gone_.Reset();
    key_.reset();
    ++generation_;
  }

  bool Awaits(const blink::WebInputEvent& event) const { return key_ && key_->Is(event); }

  void OnInputEventAck(const content::RenderWidgetHost&,
                       blink::mojom::InputEventResultSource,
                       blink::mojom::InputEventResultState,
                       const blink::WebInputEvent& event) override {
    if (!Awaits(event)) {
      return;
    }
    Heard(event);
    acks_.Reset();
    gone_.Reset();
    UnclaimedSoon();
  }

  void UnclaimedSoon() {
    base::SingleThreadTaskRunner::GetCurrentDefault()->PostTask(
        FROM_HERE, base::BindOnce(
                       [](const Answer* answer, unsigned generation) {
                         if (answer->generation_ == generation && answer->key_) {
                           Unclaimed();
                         }
                       },
                       base::Unretained(this), generation_));
  }

  void RenderWidgetHostDestroyed(content::RenderWidgetHost*) override {
    acks_.Reset();
    gone_.Reset();
    UnclaimedSoon();
  }

 private:
  std::optional<Key> key_;
  unsigned generation_ = 0;
  base::ScopedObservation<content::RenderWidgetHost, content::RenderWidgetHost::InputEventObserver>
      acks_{this};
  base::ScopedObservation<content::RenderWidgetHost, content::RenderWidgetHostObserver> gone_{this};
};

struct State {
  bc_id tab = 0;
  bool in_core = false;
  std::vector<input::NativeWebKeyboardEvent> keys;
  std::set<int> down;
  Answer answer;
  base::OneShotTimer timer;
  std::optional<input::NativeWebKeyboardEvent> asked;
  page_answer_rule::Wait wait;
  base::OneShotTimer silent;
};

Asking g_asking;

State& Held() {
  static base::NoDestructor<State> state;
  return *state;
}

void HoldComposition(bc_id tab, bool hold, bool claimed) {
#if BUILDFLAG(IS_LINUX)
  if (Window* window = Window::Showing(tab); window && window->widget()) {
    platform::HoldPageComposition(window->widget(), hold, claimed);
  }
#endif
}

std::pair<bc_id, std::vector<input::NativeWebKeyboardEvent>> End(bool claimed) {
  State& held = Held();
  held.timer.Stop();
  held.silent.Stop();
  held.wait.Forget();
  held.asked.reset();
  held.answer.Forget();
  held.down.clear();
  if (held.tab) {
    HoldComposition(held.tab, false, claimed);
  }
  return {std::exchange(held.tab, 0), std::move(held.keys)};
}

content::RenderWidgetHost* WidgetOf(bc_id tab) {
  content::WebContents* contents = Tab::FromId(tab);
  if (!contents) {
    return nullptr;
  }
  content::RenderFrameHost* frame = contents->GetFocusedFrame();
  return (frame ? frame : contents->GetPrimaryMainFrame())->GetRenderWidgetHost();
}

void Heard(const blink::WebInputEvent& event) {
  State& held = Held();
  held.wait.Answered(KeyOf(event));
  held.silent.Stop();
}

void PageSilent() {
  State& held = Held();
  if (!held.asked || !held.wait.GiveUp()) {
    return;
  }
  const bc_id tab = held.tab;
  const input::NativeWebKeyboardEvent key = *held.asked;
  fprintf(stderr, "browser: the page didn't answer a shortcut in %lld ms, taken back\n",
          static_cast<long long>(page_answer_rule::kWaitFor.InMilliseconds()));
  content::WebContents* contents = Tab::FromId(tab);
  if (!contents) {
    return;
  }
  if (Tab::AskAppAboutKey(Host().tab_key_unhandled, tab, key,
                          contents->IsFocusedElementEditable())) {
    if (Tab* each = Tab::Get(tab)) {
      each->PageKeyTakenBack(key.TimeStamp());
    }
  }
}

void Unclaimed() {
  if (!Held().tab) {
    return;
  }
  auto [tab, keys] = End(false);
  if (const auto unclaimed = Host().held_keys_unclaimed) {
    unclaimed(Host().context);
  }
  if (!keys.empty()) {
    fprintf(stderr, "browser: held %zu keys went to the page\n", keys.size());
  }
  for (const input::NativeWebKeyboardEvent& press : keys) {
    content::RenderWidgetHost* widget = WidgetOf(tab);
    if (!widget) {
      return;
    }
    widget->ForwardKeyboardEvent(press);
    const char16_t typed = press.text[0];
    const int shortcut = blink::WebInputEvent::kControlKey | blink::WebInputEvent::kMetaKey;
    if (typed >= 0x20 && typed != 0x7f && !(press.GetModifiers() & shortcut)) {
      input::NativeWebKeyboardEvent character = press;
      character.SetType(blink::WebInputEvent::Type::kChar);
      character.windows_key_code = typed;
      widget->ForwardKeyboardEvent(character);
    }
    input::NativeWebKeyboardEvent release = press;
    release.SetType(blink::WebInputEvent::Type::kKeyUp);
    widget->ForwardKeyboardEvent(release);
  }
}

}

base::AutoReset<Asking> AskingAbout(bc_id tab, const input::NativeWebKeyboardEvent& key) {
  return base::AutoReset<Asking>(&g_asking, Asking{tab, &key});
}

void Hold(bool in_core) {
  if (!g_asking.tab || !g_asking.key) {
    return;
  }
  if (Held().tab && Held().tab != g_asking.tab) {
    Unclaimed();
  }
  State& held = Held();
  held.tab = g_asking.tab;
  held.in_core = in_core;
  held.answer.Await(WidgetOf(held.tab), {g_asking.key->TimeStamp(), g_asking.key->dom_code});
  held.timer.Start(FROM_HERE, kHoldFor, base::BindOnce(&Unclaimed));
  Tab* tab = Tab::Get(held.tab);
  if (tab && !tab->system_page()) {
    held.asked = *g_asking.key;
    held.wait.Ask(KeyOf(*g_asking.key));
    held.silent.Start(FROM_HERE, page_answer_rule::kWaitFor, base::BindOnce(&PageSilent));
  }
  HoldComposition(held.tab, true, false);
}

bool Holds(bc_id tab, const input::NativeWebKeyboardEvent& event) {
  State& held = Held();
  if (!held.tab || tab != held.tab || !held.in_core) {
    return false;
  }
  switch (event.GetType()) {
    case blink::WebInputEvent::Type::kRawKeyDown:
      held.keys.push_back(event);
      held.down.insert(event.dom_code);
      return true;
    case blink::WebInputEvent::Type::kKeyUp:
      return held.down.contains(event.dom_code);
    default:
      return false;
  }
}

void Answered(bc_id tab, const input::NativeWebKeyboardEvent& key, bool used) {
  State& held = Held();
  if (tab != held.tab || !held.answer.Awaits(key)) {
    return;
  }
  Heard(key);
  if (!used) {
    held.answer.UnclaimedSoon();
    return;
  }
  held.answer.Forget();
  if (!held.in_core) {
    End(true);
  }
}

bool AnsweredLate(const input::NativeWebKeyboardEvent& key) {
  return key.GetType() == blink::WebInputEvent::Type::kRawKeyDown && Held().wait.Late(KeyOf(key));
}

void Give(void (*take)(void* context, const bc_key* keys, size_t count), void* context) {
  auto [tab, keys] = End(true);
  if (keys.empty() || !take) {
    return;
  }
  std::vector<std::string> names;
  std::vector<uint32_t> modifiers(keys.size());
  for (size_t i = 0; i < keys.size(); i++) {
    names.push_back(Tab::KeyName(keys[i], &modifiers[i]));
  }
  std::vector<bc_key> given;
  for (size_t i = 0; i < keys.size(); i++) {
    given.push_back({names[i].c_str(), modifiers[i], false, ""});
  }
  take(context, given.data(), given.size());
}

}
