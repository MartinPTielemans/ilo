#ifndef BROWSER_CORE_BOOSTS_H_
#define BROWSER_CORE_BOOSTS_H_

#include <map>
#include <optional>
#include <set>
#include <string>
#include <string_view>

#include "base/memory/raw_ptr.h"
#include "base/memory/weak_ptr.h"
#include "base/scoped_multi_source_observation.h"
#include "browser_core/boost_script.h"
#include "browser_core/public/browser_core.h"
#include "content/public/browser/global_routing_id.h"
#include "content/public/browser/render_widget_host.h"
#include "content/public/browser/render_widget_host_observer.h"
#include "content/public/browser/web_contents_observer.h"
#include "content/public/browser/web_contents_user_data.h"
#include "third_party/blink/public/common/input/web_mouse_event.h"
#include "url/gurl.h"

class Profile;

namespace browser_core {

class Boosts : public content::WebContentsObserver,
               public content::WebContentsUserData<Boosts>,
               public content::RenderWidgetHostObserver {
 public:
  ~Boosts() override;

  static std::string SiteOf(const GURL& url);
  static void Set(bc_id profile, std::string_view site, std::string_view css);
  static void SetSpaceColors(bc_id space, const bc_boost_colors* colors);
  static void SpacesChanged();

  static boost_script::State SetScript(bc_id profile,
                                       std::string_view site,
                                       std::optional<std::string_view> script);
  static boost_script::State ScriptState(bc_id profile,
                                         std::string_view site,
                                         std::string_view script);
  static bool TurnOnScript(bc_id profile, std::string_view site, std::string_view script);
  static void ForgetScript(bc_id profile, std::string_view site);
  static void RegisterPrefs();

  void Zap(bool on);
  bool zapping() const { return zapping_; }
  void EndZap(bool tell);

 private:
  friend class content::WebContentsUserData<Boosts>;

  Boosts(content::WebContents* contents, bc_id tab);

  void Apply(content::RenderFrameHost* frame);
  std::optional<bc_boost_colors> SpaceColors() const;
  void Reapply();
  void Took(content::RenderFrameHost* frame, bool boosted);
  void RunScript(content::RenderFrameHost* frame);
  void Hook(content::RenderWidgetHost* widget);
  void Unhook();
  bool OnMouse(content::RenderWidgetHost* widget, const blink::WebMouseEvent& event);
  void Zapped(base::Value selector);

  void DidFinishNavigation(content::NavigationHandle* navigation) override;
  void RenderFrameCreated(content::RenderFrameHost* frame) override;
  void RenderFrameDeleted(content::RenderFrameHost* frame) override;
  void PrimaryPageChanged(content::Page& page) override;
  void DOMContentLoaded(content::RenderFrameHost* frame) override;
  void WebContentsDestroyed() override;
  void RenderWidgetHostDestroyed(content::RenderWidgetHost* widget) override;

  const bc_id tab_;
  bool zapping_ = false;
  std::set<content::GlobalRenderFrameHostId> boosted_frames_;
  std::optional<bc_boost_colors> colors_;
  std::map<raw_ptr<content::RenderWidgetHost>, content::RenderWidgetHost::MouseEventCallback>
      hooked_;
  base::ScopedMultiSourceObservation<content::RenderWidgetHost, content::RenderWidgetHostObserver>
      widgets_{this};
  base::WeakPtrFactory<Boosts> weak_factory_{this};

  WEB_CONTENTS_USER_DATA_KEY_DECL();
};

}

#endif
