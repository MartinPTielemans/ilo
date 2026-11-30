#ifndef BROWSER_CORE_ARRANGE_H_
#define BROWSER_CORE_ARRANGE_H_

#include <cstdint>
#include <map>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "base/scoped_multi_source_observation.h"
#include "base/time/time.h"
#include "base/timer/timer.h"
#include "base/values.h"
#include "browser_core/arrangement.h"
#include "browser_core/public/browser_core.h"
#include "content/public/browser/render_widget_host.h"
#include "content/public/browser/render_widget_host_observer.h"
#include "content/public/browser/web_contents_observer.h"
#include "content/public/browser/web_contents_user_data.h"
#include "third_party/blink/public/common/input/web_mouse_event.h"

namespace browser_core {

class Arrange : public content::WebContentsObserver,
                public content::WebContentsUserData<Arrange>,
                public content::RenderWidgetHostObserver,
                public content::RenderWidgetHost::InputEventObserver {
 public:
  struct Look {
    uint32_t accent = 0;
    uint32_t label = 0;
    uint32_t ink = 0;
    double line_width = 0;
    double radius = 0;
    std::vector<std::pair<std::string, std::string>> kinds;
    std::string other;
    double rest = 0.3;
    double room_omega = 25;
    double land_response = 0.13;
    double land_damping = 0.9;
  };

  ~Arrange() override;

  static void RegisterProfilePrefs();
  static int Set(bc_id profile, std::string_view site, std::optional<std::string_view> bytes);
  static bool TurnOn(bc_id profile, std::string_view site, std::string_view bytes);

  static void SetLift(const arrangement::Lift& lift);

  bool Start(const Look& look);
  void End(bool tell);
  bool on() const { return on_; }
  void Do(int action);
  void Load();

 private:
  friend class content::WebContentsUserData<Arrange>;

  Arrange(content::WebContents* contents, bc_id tab);

  void Run(std::string_view op,
           base::DictValue arg,
           base::OnceCallback<void(base::Value)> done = {});
  void RunScript(std::string_view op, const std::string& arg, bool whole,
                 base::OnceCallback<void(base::Value)> done);
  void HoldEnded();
  void Fits(base::Value answer);
  void Answered(base::Value answer);
  void Saved(const base::DictValue& arrangement);
  void Tell(const base::DictValue& state);

  void Hook(content::RenderWidgetHost* widget);
  void Unhook();
  bool OnMouse(content::RenderWidgetHost* widget, const blink::WebMouseEvent& event);
  void Move();
  void Moved(base::Value answer);
  void Rest();
  void Settle();

  std::string Site() const;
  std::string Placed() const;
  double Zoom() const;

  void DidFinishNavigation(content::NavigationHandle* navigation) override;
  void RenderFrameCreated(content::RenderFrameHost* frame) override;
  void PrimaryPageChanged(content::Page& page) override;
  void WebContentsDestroyed() override;
  void RenderWidgetHostDestroyed(content::RenderWidgetHost* widget) override;
  void OnInputEvent(const content::RenderWidgetHost& widget,
                    const blink::WebInputEvent& event,
                    InputEventSource source) override;

  const bc_id tab_;
  bool on_ = false;
  bool installed_ = false;
  bool pressed_ = false;
  bool moving_ = false;
  bool scrolling_ = false;
  std::optional<base::DictValue> move_;
  std::optional<base::DictValue> pointer_;
  std::optional<base::DictValue> told_;
  base::TimeDelta rest_after_ = base::Seconds(Look().rest);
  base::OneShotTimer rest_;
  base::OneShotTimer settle_;
  base::OneShotTimer hold_;
  std::map<raw_ptr<content::RenderWidgetHost>, content::RenderWidgetHost::MouseEventCallback>
      hooked_;
  base::ScopedMultiSourceObservation<content::RenderWidgetHost, content::RenderWidgetHostObserver>
      widgets_{this};
  base::ScopedMultiSourceObservation<content::RenderWidgetHost,
                                     content::RenderWidgetHost::InputEventObserver>
      inputs_{this};
  base::WeakPtrFactory<Arrange> weak_factory_{this};

  WEB_CONTENTS_USER_DATA_KEY_DECL();
};

}

#endif
