#ifndef BROWSER_CORE_POINT_H_
#define BROWSER_CORE_POINT_H_

#include <cstdint>
#include <map>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "base/containers/flat_map.h"
#include "base/containers/span.h"
#include "base/functional/callback.h"
#include "base/memory/raw_ptr.h"
#include "base/memory/scoped_refptr.h"
#include "base/memory/weak_ptr.h"
#include "base/scoped_multi_source_observation.h"
#include "base/types/expected.h"
#include "base/values.h"
#include "browser_core/public/browser_core.h"
#include "content/public/browser/devtools_agent_host_client.h"
#include "content/public/browser/render_widget_host.h"
#include "content/public/browser/render_widget_host_observer.h"
#include "content/public/browser/web_contents_observer.h"
#include "content/public/browser/web_contents_user_data.h"
#include "third_party/blink/public/common/input/web_mouse_event.h"
#include "ui/gfx/geometry/point_f.h"
#include "ui/gfx/geometry/rect_f.h"

class SkBitmap;

namespace content {
class DevToolsAgentHost;
}

namespace browser_core {

class PagePoint : public content::WebContentsObserver,
                  public content::WebContentsUserData<PagePoint>,
                  public content::DevToolsAgentHostClient,
                  public content::RenderWidgetHostObserver {
 public:
  PagePoint(const PagePoint&) = delete;
  PagePoint& operator=(const PagePoint&) = delete;
  ~PagePoint() override;

  static int May(content::WebContents& contents, std::string_view agent);

  int Start(std::string agent);
  void End(bool tell);
  void Do(int action);

  bool on() const { return on_; }
  const std::string& agent() const { return agent_; }

 private:
  friend class content::WebContentsUserData<PagePoint>;

  using Reply = base::OnceCallback<void(const base::DictValue* result)>;

  struct Shown {
    int node = 0;
    std::string kind;
    std::string name;
    gfx::RectF box;
  };

  struct Link {
    int node = 0;
    std::string name;
  };

  struct Picked;

  PagePoint(content::WebContents* contents, bc_id tab);

  void Hook(content::RenderWidgetHost* widget);
  void Unhook();
  bool OnMouse(content::RenderWidgetHost* widget, const blink::WebMouseEvent& event);

  void Ask(gfx::PointF point);
  void HitTest(gfx::PointF point, const base::DictValue* metrics);
  void Ancestors(const base::DictValue* node);
  void Chain(const base::DictValue* result);
  void Show();
  void Described(Link link, const base::DictValue* result);
  void Boxed(Link link, std::string kind, const base::DictValue* result);
  void Hover(std::optional<Shown> shown);
  void Asked();

  void Pick();
  void Document(Picked picked, const base::DictValue* result);
  void Styled(Picked picked, const base::DictValue* result);
  bool Readable(const std::string& frame);
  void Texted(Picked picked, std::string text, bool withheld);
  void Drawn(Picked picked, base::expected<SkBitmap, std::string> picture);
  void Encoded(Picked picked, std::optional<std::vector<uint8_t>> png);
  void Report(const Picked& picked);

  void Send(const char* method, base::DictValue params, Reply reply);
  void Detach();

  double Zoom();

  void RenderFrameCreated(content::RenderFrameHost* frame) override;
  void PrimaryPageChanged(content::Page& page) override;
  void WebContentsDestroyed() override;

  void RenderWidgetHostDestroyed(content::RenderWidgetHost* widget) override;

  void DispatchProtocolMessage(content::DevToolsAgentHost* agent_host,
                               base::span<const uint8_t> message) override;
  void AgentHostClosed(content::DevToolsAgentHost* agent_host) override;

  const bc_id tab_;
  bool on_ = false;
  std::string agent_;

  std::map<raw_ptr<content::RenderWidgetHost>, content::RenderWidgetHost::MouseEventCallback>
      hooked_;
  base::ScopedMultiSourceObservation<content::RenderWidgetHost, content::RenderWidgetHostObserver>
      widgets_{this};
  bool pressed_ = false;

  scoped_refptr<content::DevToolsAgentHost> agent_host_;
  int next_command_ = 1;
  base::flat_map<int, Reply> replies_;
  bool accessible_ = false;
  int turn_ = 0;

  bool asking_ = false;
  std::optional<gfx::PointF> waiting_;
  std::vector<Link> chain_;
  std::string frame_;
  size_t at_ = 0;
  std::optional<Shown> shown_;
  bool picking_ = false;

  base::WeakPtrFactory<PagePoint> weak_factory_{this};

  WEB_CONTENTS_USER_DATA_KEY_DECL();
};

}

#endif
