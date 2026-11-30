#ifndef BROWSER_CORE_CAPTURE_H_
#define BROWSER_CORE_CAPTURE_H_

#include <cstdint>
#include <optional>
#include <vector>

#include "base/containers/flat_map.h"
#include "base/functional/callback.h"
#include "base/memory/scoped_refptr.h"
#include "base/memory/weak_ptr.h"
#include "base/values.h"
#include "content/public/browser/devtools_agent_host_client.h"
#include "content/public/browser/render_widget_host_view.h"
#include "content/public/browser/web_contents_user_data.h"
#include "ui/gfx/geometry/point_f.h"
#include "ui/gfx/geometry/rect_f.h"
#include "ui/gfx/geometry/size.h"

namespace content {
class DevToolsAgentHost;
}

namespace browser_core {

void PicturePage(content::WebContents* contents, uint64_t request, gfx::Size at_most);

class PageCapture : public content::WebContentsUserData<PageCapture>,
                    public content::DevToolsAgentHostClient {
 public:
  PageCapture(const PageCapture&) = delete;
  PageCapture& operator=(const PageCapture&) = delete;
  ~PageCapture() override;

  void ElementAt(gfx::PointF point);
  void Capture(uint64_t request, bool full_page, gfx::RectF rect);
  void End();

 private:
  friend class content::WebContentsUserData<PageCapture>;

  using Reply = base::OnceCallback<void(const base::DictValue* result)>;

  explicit PageCapture(content::WebContents* contents);

  void Send(const char* method, base::DictValue params, Reply reply);
  void Detach();

  void AskElementAt(gfx::PointF point);
  void HitTest(gfx::PointF point, double zoom, const base::DictValue* metrics);
  void Box(gfx::PointF point, double zoom, const base::DictValue* node);
  void Answer(gfx::PointF point, gfx::RectF box);

  void CopiedSurface(uint64_t request, const content::CopyFromSurfaceResult& result);
  void Screenshot(uint64_t request, const base::DictValue* result);
  void Captured(uint64_t request, std::optional<std::vector<uint8_t>> png);
  void ReportCaptured(uint64_t request, std::optional<std::vector<uint8_t>> png);

  double Zoom();

  void DispatchProtocolMessage(content::DevToolsAgentHost* agent_host,
                               base::span<const uint8_t> message) override;
  void AgentHostClosed(content::DevToolsAgentHost* agent_host) override;

  scoped_refptr<content::DevToolsAgentHost> agent_host_;
  int next_command_ = 1;
  base::flat_map<int, Reply> replies_;
  bool asking_ = false;
  std::optional<gfx::PointF> waiting_;
  base::WeakPtrFactory<PageCapture> weak_factory_{this};

  WEB_CONTENTS_USER_DATA_KEY_DECL();
};

}

#endif
