#include "browser_core/top_bar_probe.h"

#include <cmath>
#include <limits>
#include <optional>
#include <string>
#include <string_view>

#include "base/functional/bind.h"
#include "base/strings/strcat.h"
#include "base/strings/string_number_conversions.h"
#include "base/time/time.h"
#include "browser_core/tab.h"
#include "browser_core/top_bar_probe_rule.h"
#include "chrome/common/chrome_isolated_world_ids.h"
#include "content/public/browser/host_zoom_map.h"
#include "content/public/browser/navigation_handle.h"
#include "content/public/browser/render_frame_host.h"
#include "content/public/browser/web_contents.h"
#include "third_party/blink/public/common/input/web_input_event.h"
#include "third_party/blink/public/common/input/web_keyboard_event.h"
#include "third_party/blink/public/common/page/page_zoom.h"
#include "ui/events/keycodes/keyboard_codes.h"

namespace browser_core {

namespace {

using Type = blink::WebInputEvent::Type;

constexpr base::TimeDelta kSettle = base::Milliseconds(120);

constexpr char16_t kScript[] = uR"((zoom, y, offsets, fullWidth) => {
  const pressableTags = new Set(['a', 'button', 'input', 'select', 'textarea']);
  const pressableRoles = new Set(['button', 'link', 'tab', 'searchbox', 'combobox', 'menuitem']);
  const barTags = new Set(['header', 'nav']);
  const barRoles = new Set(['banner', 'navigation', 'toolbar', 'menubar']);
  const root = (e) => !e || e === document.body || e === document.documentElement;
  const role = (e) => (e.getAttribute('role') || '').trim().toLowerCase().split(/\s+/)[0];
  const pressable = (e) => {
    if (!e) return false;
    if (getComputedStyle(e).cursor === 'pointer') return true;
    for (let depth = 0; !root(e) && depth < 32; e = e.parentElement, depth++) {
      if (pressableTags.has(e.localName) || e.isContentEditable || pressableRoles.has(role(e))) {
        return true;
      }
    }
    return false;
  };
  const bar = (e) => barTags.has(e.localName) || barRoles.has(role(e)) ||
      ['fixed', 'sticky'].includes(getComputedStyle(e).position);
  const width = document.documentElement.clientWidth || innerWidth;
  const mid = innerWidth / 2;
  const top = y / zoom;
  const samples = [];
  for (const offset of offsets) {
    samples.push(pressable(document.elementFromPoint(mid + offset / zoom, top)));
    if (samples.at(-1)) return {samples, candidate: null};
  }
  for (let e = document.elementFromPoint(mid, top), depth = 0; !root(e) && depth < 32;
       e = e.parentElement, depth++) {
    const box = e.getBoundingClientRect();
    if (box.width / width < fullWidth) continue;
    let isBar = false;
    for (let b = e; !root(b) && depth < 32; b = b.parentElement, depth++) {
      if (bar(b)) {
        isBar = true;
        break;
      }
    }
    return {
      samples,
      candidate: {
        top: box.top * zoom, height: box.height * zoom, width: box.width / width, bar: isBar,
      },
    };
  }
  return {samples, candidate: null};
})";

std::u16string Call(double zoom) {
  std::u16string offsets;
  for (float offset : kTopBarProbeXOffsets) {
    base::StrAppend(&offsets, {offsets.empty() ? u"" : u",", base::NumberToString16(offset)});
  }
  return base::StrCat({u"(", kScript, u")(", base::NumberToString16(zoom), u",",
                       base::NumberToString16(kTopBarProbeY), u",[", offsets, u"],",
                       base::NumberToString16(kTopBarFullWidthRatio), u")"});
}

float Number(const base::DictValue& dict, std::string_view key) {
  return static_cast<float>(
      dict.FindDouble(key).value_or(std::numeric_limits<double>::quiet_NaN()));
}

bool Scrolls(const blink::WebInputEvent& event) {
  switch (event.GetType()) {
    case Type::kMouseWheel:
    case Type::kGestureScrollUpdate:
    case Type::kGestureScrollEnd:
    case Type::kGestureFlingStart:
      return true;
    case Type::kRawKeyDown:
      switch (static_cast<const blink::WebKeyboardEvent&>(event).windows_key_code) {
        case ui::VKEY_SPACE:
        case ui::VKEY_PRIOR:
        case ui::VKEY_NEXT:
        case ui::VKEY_END:
        case ui::VKEY_HOME:
        case ui::VKEY_UP:
        case ui::VKEY_DOWN:
          return true;
        default:
          return false;
      }
    default:
      return false;
  }
}

}

TopBarProbe::TopBarProbe(content::WebContents* contents)
    : content::WebContentsObserver(contents),
      content::WebContentsUserData<TopBarProbe>(*contents) {
  Watch();
}

TopBarProbe::~TopBarProbe() = default;

void TopBarProbe::Watch() {
  input_.Reset();
  widget_.Reset();
  content::RenderWidgetHost* widget = web_contents()->GetPrimaryMainFrame()->GetRenderWidgetHost();
  if (widget) {
    input_.Observe(widget);
    widget_.Observe(widget);
  }
}

void TopBarProbe::ProbeSoon() {
  settle_.Start(FROM_HERE, kSettle, base::BindOnce(&TopBarProbe::Probe, base::Unretained(this)));
}

void TopBarProbe::Probe() {
  content::RenderFrameHost* frame = web_contents()->GetPrimaryMainFrame();
  if (!frame->IsRenderFrameLive()) {
    return;
  }
  const double zoom =
      blink::ZoomLevelToZoomFactor(content::HostZoomMap::GetZoomLevel(web_contents()));
  frame->ExecuteJavaScriptInIsolatedWorld(
      Call(std::isfinite(zoom) && zoom > 0 ? zoom : 1.0),
      base::BindOnce(&TopBarProbe::Probed, probing_.GetWeakPtr()),
      ISOLATED_WORLD_ID_CHROME_INTERNAL);
}

void TopBarProbe::Probed(base::Value facts) {
  const base::DictValue* dict = facts.GetIfDict();
  const base::ListValue* list = dict ? dict->FindList("samples") : nullptr;
  Tab* tab = Tab::FromWebContents(web_contents());
  if (!list || !tab) {
    return;
  }
  TopBarSamples samples;
  for (size_t index = 0; index < samples.size() && index < list->size(); ++index) {
    samples[index].is_interactive = (*list)[index].GetIfBool().value_or(false);
  }
  std::optional<TopBarCandidate> candidate;
  if (const base::DictValue* box = dict->FindDict("candidate")) {
    candidate = TopBarCandidate{.top_px = Number(*box, "top"),
                                .height_px = Number(*box, "height"),
                                .width_ratio = Number(*box, "width"),
                                .is_header_landmark_or_bar = box->FindBool("bar").value_or(false)};
  }
  tab->TopBarProbed(DecideTopBar(samples, candidate ? &*candidate : nullptr));
}

void TopBarProbe::DidFinishNavigation(content::NavigationHandle* navigation) {
  if (!navigation->IsInPrimaryMainFrame() || !navigation->HasCommitted() ||
      navigation->IsSameDocument()) {
    return;
  }
  settle_.Stop();
  probing_.InvalidateWeakPtrs();
  Watch();
  if (navigation->IsServedFromBackForwardCache()) {
    ProbeSoon();
  }
}

void TopBarProbe::DidFinishLoad(content::RenderFrameHost* frame, const GURL&) {
  if (frame->IsInPrimaryMainFrame()) {
    ProbeSoon();
  }
}

void TopBarProbe::PrimaryMainFrameWasResized(bool) {
  ProbeSoon();
}

void TopBarProbe::OnInputEvent(const content::RenderWidgetHost&,
                               const blink::WebInputEvent& event,
                               InputEventSource) {
  if (Scrolls(event)) {
    ProbeSoon();
  }
}

void TopBarProbe::RenderWidgetHostDestroyed(content::RenderWidgetHost*) {
  input_.Reset();
  widget_.Reset();
}

WEB_CONTENTS_USER_DATA_KEY_IMPL(TopBarProbe);

}
