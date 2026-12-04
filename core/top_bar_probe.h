#ifndef BROWSER_CORE_TOP_BAR_PROBE_H_
#define BROWSER_CORE_TOP_BAR_PROBE_H_

#include "base/memory/weak_ptr.h"
#include "base/scoped_observation.h"
#include "base/timer/timer.h"
#include "base/values.h"
#include "content/public/browser/render_widget_host.h"
#include "content/public/browser/render_widget_host_observer.h"
#include "content/public/browser/web_contents_observer.h"
#include "content/public/browser/web_contents_user_data.h"

namespace browser_core {

class TopBarProbe : public content::WebContentsObserver,
                    public content::WebContentsUserData<TopBarProbe>,
                    public content::RenderWidgetHost::InputEventObserver,
                    public content::RenderWidgetHostObserver {
 public:
  ~TopBarProbe() override;

 private:
  friend class content::WebContentsUserData<TopBarProbe>;
  explicit TopBarProbe(content::WebContents* contents);

  void Watch();
  void ProbeSoon();
  void Probe();
  void Probed(base::Value facts);

  void DidFinishNavigation(content::NavigationHandle* navigation) override;
  void DidFinishLoad(content::RenderFrameHost* frame, const GURL& url) override;
  void PrimaryMainFrameWasResized(bool width_changed) override;
  void OnInputEvent(const content::RenderWidgetHost& widget,
                    const blink::WebInputEvent& event,
                    InputEventSource source) override;
  void RenderWidgetHostDestroyed(content::RenderWidgetHost* widget) override;

  base::OneShotTimer settle_;
  base::ScopedObservation<content::RenderWidgetHost, content::RenderWidgetHost::InputEventObserver>
      input_{this};
  base::ScopedObservation<content::RenderWidgetHost, content::RenderWidgetHostObserver> widget_{
      this};
  base::WeakPtrFactory<TopBarProbe> probing_{this};

  WEB_CONTENTS_USER_DATA_KEY_DECL();
};

}

#endif
