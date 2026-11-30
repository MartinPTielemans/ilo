#include "browser_core/capture.h"

#include <algorithm>
#include <cmath>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "base/base64.h"
#include "base/containers/span.h"
#include "base/functional/bind.h"
#include "base/functional/callback_helpers.h"
#include "base/json/json_reader.h"
#include "base/json/json_writer.h"
#include "base/memory/weak_ptr.h"
#include "base/strings/string_number_conversions.h"
#include "base/task/single_thread_task_runner.h"
#include "base/task/thread_pool.h"
#include "base/time/time.h"
#include "browser_core/host.h"
#include "browser_core/platform/window_views.h"
#include "browser_core/tab.h"
#include "browser_core/window.h"
#include "components/viz/common/frame_sinks/copy_output_result.h"
#include "content/public/browser/devtools_agent_host.h"
#include "content/public/browser/host_zoom_map.h"
#include "content/public/browser/render_frame_host.h"
#include "content/public/browser/render_widget_host_view.h"
#include "content/public/browser/web_contents.h"
#include "skia/ext/image_operations.h"
#include "third_party/blink/public/common/page/page_zoom.h"
#include "third_party/skia/include/core/SkBitmap.h"
#include "third_party/skia/include/core/SkColorSpace.h"
#include "third_party/skia/include/core/SkImageInfo.h"
#include "ui/gfx/codec/png_codec.h"
#include "ui/gfx/geometry/insets.h"
#include "ui/gfx/geometry/rect.h"
#include "ui/gfx/geometry/rect_conversions.h"
#include "ui/gfx/geometry/size_conversions.h"
#include "ui/native_theme/native_theme.h"

namespace browser_core {

namespace {

gfx::Size PngSize(const std::vector<uint8_t>& png) {
  if (png.size() < 24) {
    return gfx::Size();
  }
  auto read = [&](size_t at) {
    return static_cast<int>(png[at] << 24 | png[at + 1] << 16 | png[at + 2] << 8 | png[at + 3]);
  };
  return gfx::Size(read(16), read(20));
}

struct Pixels {
  std::vector<uint8_t> bgra;
  int width = 0;
  int height = 0;
};

std::optional<Pixels> ToPixels(const SkBitmap& bitmap) {
  const SkImageInfo info = SkImageInfo::Make(bitmap.width(), bitmap.height(),
                                             kBGRA_8888_SkColorType, kUnpremul_SkAlphaType,
                                             SkColorSpace::MakeSRGB());
  Pixels pixels{std::vector<uint8_t>(info.computeMinByteSize()), bitmap.width(), bitmap.height()};
  if (pixels.bgra.empty() ||
      !bitmap.readPixels(info, pixels.bgra.data(), info.minRowBytes(), 0, 0)) {
    return std::nullopt;
  }
  return pixels;
}

gfx::Size Fitted(gfx::Size whole, gfx::Size at_most) {
  if (at_most.IsEmpty() || whole.IsEmpty()) {
    return whole;
  }
  const float scale =
      std::min({1.f, static_cast<float>(at_most.width()) / whole.width(),
                static_cast<float>(at_most.height()) / whole.height()});
  const gfx::Size fitted = gfx::ScaleToFlooredSize(whole, scale);
  return gfx::Size(std::max(fitted.width(), 1), std::max(fitted.height(), 1));
}

std::optional<Pixels> PngToPixels(gfx::Size at_most, std::optional<std::vector<uint8_t>> png) {
  if (!png) {
    return std::nullopt;
  }
  SkBitmap bitmap = gfx::PNGCodec::Decode(*png);
  if (bitmap.drawsNothing()) {
    return std::nullopt;
  }
  const gfx::Size whole(bitmap.width(), bitmap.height());
  const gfx::Size fitted = Fitted(whole, at_most);
  if (fitted != whole) {
    bitmap = skia::ImageOperations::Resize(bitmap, skia::ImageOperations::RESIZE_GOOD,
                                           fitted.width(), fitted.height());
  }
  return ToPixels(bitmap);
}

int ScrollbarSize(int side) {
  const int size = std::ceil(
      ui::NativeTheme::GetInstanceForWeb()
          ->GetPartSize(ui::NativeTheme::Part::kScrollbarVerticalTrack,
                        ui::NativeTheme::State::kNormal,
                        ui::NativeTheme::ExtraParams(
                            std::in_place_type<ui::NativeTheme::ScrollbarTrackExtraParams>))
          .width());
  return side - size > 4 * size ? size : 0;
}

void Pictured(bc_id tab, uint64_t request, std::optional<Pixels> pixels) {
  LogHandover("picture made", "tab " + base::NumberToString(tab));
  if (Host().tab_pictured) {
    Host().tab_pictured(Host().context, tab, request, pixels ? pixels->bgra.data() : nullptr,
                        pixels ? pixels->width : 0, pixels ? pixels->height : 0);
  }
}

void NoPicture(bc_id tab, uint64_t request) {
  base::SingleThreadTaskRunner::GetCurrentDefault()->PostTask(
      FROM_HERE, base::BindOnce(&Pictured, tab, request, std::nullopt));
}

void PictureOnWorker(bc_id tab, uint64_t request, base::OnceCallback<std::optional<Pixels>()> make) {
  base::ThreadPool::PostTaskAndReplyWithResult(FROM_HERE, {base::TaskPriority::USER_BLOCKING},
                                               std::move(make),
                                               base::BindOnce(&Pictured, tab, request));
}

void CopyPage(base::WeakPtr<content::WebContents> contents,
              bc_id tab,
              uint64_t request,
              gfx::Size at_most,
              bool wait) {
  content::RenderWidgetHostView* view = contents ? contents->GetRenderWidgetHostView() : nullptr;
  if (!view) {
    NoPicture(tab, request);
    return;
  }
  gfx::Rect copied(view->GetViewBounds().size());
  copied.Inset(
      gfx::Insets::TLBR(0, 0, ScrollbarSize(copied.height()), ScrollbarSize(copied.width())));
  const gfx::Size whole = gfx::ScaleToCeiledSize(copied.size(), view->GetDeviceScaleFactor());
  const gfx::Size fitted = Fitted(whole, at_most);
  base::ScopedClosureRunner held;
  if (!view->IsShowing()) {
    Window* window = Window::Holding(tab);
    held = platform::DrawUnseen(window ? window->widget() : nullptr, contents->GetNativeView());
  }
  base::ScopedClosureRunner drawing =
      contents->IncrementCapturerCount(gfx::Size(), true,
                                       false, false);
  view->CopyFromSurface(
      copied, fitted == whole ? gfx::Size() : fitted, base::TimeDelta(),
      base::BindOnce(
          [](base::WeakPtr<content::WebContents> contents, bc_id tab, uint64_t request,
             gfx::Size at_most, bool wait, base::ScopedClosureRunner held,
             base::ScopedClosureRunner drawing, const content::CopyFromSurfaceResult& result) {
            LogHandover("picture copied", "tab " + base::NumberToString(tab));
            if (result.has_value() && !result->bitmap.drawsNothing()) {
              PictureOnWorker(tab, request, base::BindOnce(&ToPixels, result->bitmap));
              return;
            }
            if (!wait || !contents) {
              NoPicture(tab, request);
              return;
            }
            contents->GetPrimaryMainFrame()->InsertVisualStateCallback(base::BindOnce(
                [](base::WeakPtr<content::WebContents> contents, bc_id tab, uint64_t request,
                   gfx::Size at_most, base::ScopedClosureRunner held,
                   base::ScopedClosureRunner drawing, bool drew) {
                  if (!drew || !contents) {
                    NoPicture(tab, request);
                    return;
                  }
                  CopyPage(contents, tab, request, at_most, false);
                },
                contents, tab, request, at_most, std::move(held), std::move(drawing)));
          },
          contents, tab, request, at_most, wait, std::move(held), std::move(drawing)));
}

}

void PicturePage(content::WebContents* contents, uint64_t request, gfx::Size at_most) {
  const bc_id tab = Tab::IdOf(contents);
  Tab* owner = Tab::FromWebContents(contents);
  if (platform::SystemPage* page = owner ? owner->system_page() : nullptr) {
    page->Snapshot(base::BindOnce(
        [](bc_id tab, uint64_t request, gfx::Size at_most,
           std::optional<std::vector<uint8_t>> png) {
          PictureOnWorker(tab, request, base::BindOnce(&PngToPixels, at_most, std::move(png)));
        },
        tab, request, at_most));
    return;
  }
  CopyPage(contents->GetWeakPtr(), tab, request, at_most, true);
}

PageCapture::PageCapture(content::WebContents* contents)
    : content::WebContentsUserData<PageCapture>(*contents) {}

PageCapture::~PageCapture() {
  Detach();
}

void PageCapture::ElementAt(gfx::PointF point) {
  if (asking_) {
    waiting_ = point;
    return;
  }
  AskElementAt(point);
}

void PageCapture::AskElementAt(gfx::PointF point) {
  asking_ = true;
  Send("Page.getLayoutMetrics", base::DictValue(),
       base::BindOnce(&PageCapture::HitTest, weak_factory_.GetWeakPtr(), point, Zoom()));
}

void PageCapture::HitTest(gfx::PointF point, double zoom, const base::DictValue* metrics) {
  const base::DictValue* viewport = metrics ? metrics->FindDict("cssLayoutViewport") : nullptr;
  if (!viewport) {
    Answer(point, gfx::RectF());
    return;
  }
  const double x = point.x() / zoom + viewport->FindDouble("pageX").value_or(0);
  const double y = point.y() / zoom + viewport->FindDouble("pageY").value_or(0);
  Send("DOM.getNodeForLocation",
       base::DictValue()
           .Set("x", static_cast<int>(x))
           .Set("y", static_cast<int>(y))
           .Set("ignorePointerEventsNone", true),
       base::BindOnce(&PageCapture::Box, weak_factory_.GetWeakPtr(), point, zoom));
}

void PageCapture::Box(gfx::PointF point, double zoom, const base::DictValue* node) {
  std::optional<int> id = node ? node->FindInt("backendNodeId") : std::nullopt;
  if (!id) {
    Answer(point, gfx::RectF());
    return;
  }
  Send("DOM.getBoxModel", base::DictValue().Set("backendNodeId", *id),
       base::BindOnce(
           [](base::WeakPtr<PageCapture> capture, gfx::PointF point, double zoom,
              const base::DictValue* result) {
             if (!capture) {
               return;
             }
             const base::DictValue* model = result ? result->FindDict("model") : nullptr;
             const base::ListValue* quad = model ? model->FindList("border") : nullptr;
             if (!quad || quad->size() != 8) {
               capture->Answer(point, gfx::RectF());
               return;
             }
             double left = (*quad)[0].GetIfDouble().value_or(0), right = left;
             double top = (*quad)[1].GetIfDouble().value_or(0), bottom = top;
             for (size_t i = 2; i < 8; i += 2) {
               const double x = (*quad)[i].GetIfDouble().value_or(0);
               const double y = (*quad)[i + 1].GetIfDouble().value_or(0);
               left = std::min(left, x);
               right = std::max(right, x);
               top = std::min(top, y);
               bottom = std::max(bottom, y);
             }
             capture->Answer(point, gfx::RectF(left * zoom, top * zoom, (right - left) * zoom,
                                               (bottom - top) * zoom));
           },
           weak_factory_.GetWeakPtr(), point, zoom));
}

void PageCapture::Answer(gfx::PointF point, gfx::RectF box) {
  asking_ = false;
  if (Host().tab_element_box) {
    Host().tab_element_box(Host().context, Tab::IdOf(&GetWebContents()), point.x(), point.y(),
                           bc_rect{box.x(), box.y(), box.width(), box.height()});
  }
  if (waiting_) {
    AskElementAt(*std::exchange(waiting_, std::nullopt));
  }
}

void PageCapture::Capture(uint64_t request, bool full_page, gfx::RectF rect) {
  Tab* tab = Tab::FromWebContents(&GetWebContents());
  if (platform::SystemPage* page = tab ? tab->system_page() : nullptr) {
    if (full_page || !rect.IsEmpty()) {
      Captured(request, std::nullopt);
      return;
    }
    page->Snapshot(base::BindOnce(&PageCapture::Captured, weak_factory_.GetWeakPtr(), request));
    return;
  }
  if (full_page) {
    Send("Page.captureScreenshot",
         base::DictValue().Set("format", "png").Set("captureBeyondViewport", true),
         base::BindOnce(&PageCapture::Screenshot, weak_factory_.GetWeakPtr(), request));
    return;
  }
  content::RenderWidgetHostView* view = GetWebContents().GetRenderWidgetHostView();
  if (!view) {
    Captured(request, std::nullopt);
    return;
  }
  view->CopyFromSurface(gfx::ToEnclosingRect(rect), gfx::Size(), base::TimeDelta(),
                        base::BindOnce(&PageCapture::CopiedSurface, weak_factory_.GetWeakPtr(),
                                       request));
}

void PageCapture::CopiedSurface(uint64_t request, const content::CopyFromSurfaceResult& result) {
  std::optional<std::vector<uint8_t>> png;
  if (result.has_value() && !result->bitmap.drawsNothing()) {
    SkBitmap bitmap = result->bitmap;
    if (bitmap.colorSpace() && !bitmap.colorSpace()->isSRGB()) {
      SkBitmap srgb;
      if (srgb.tryAllocPixels(bitmap.info().makeColorSpace(SkColorSpace::MakeSRGB())) &&
          bitmap.readPixels(srgb.pixmap())) {
        bitmap = srgb;
      }
    }
    png = gfx::PNGCodec::EncodeBGRASkBitmap(bitmap, true);
  }
  Captured(request, std::move(png));
}

void PageCapture::Screenshot(uint64_t request, const base::DictValue* result) {
  const std::string* data = result ? result->FindString("data") : nullptr;
  Captured(request, data ? base::Base64Decode(*data) : std::nullopt);
}

void PageCapture::Captured(uint64_t request, std::optional<std::vector<uint8_t>> png) {
  base::SingleThreadTaskRunner::GetCurrentDefault()->PostTask(
      FROM_HERE, base::BindOnce(&PageCapture::ReportCaptured, weak_factory_.GetWeakPtr(), request,
                                std::move(png)));
}

void PageCapture::ReportCaptured(uint64_t request, std::optional<std::vector<uint8_t>> png) {
  if (!Host().tab_captured) {
    return;
  }
  const gfx::Size size = png ? PngSize(*png) : gfx::Size();
  Host().tab_captured(Host().context, Tab::IdOf(&GetWebContents()), request,
                      png ? png->data() : nullptr, png ? png->size() : 0, size.width(),
                      size.height());
}

void PageCapture::End() {
  asking_ = false;
  waiting_.reset();
  Detach();
}

void PageCapture::Send(const char* method, base::DictValue params, Reply reply) {
  if (!agent_host_) {
    scoped_refptr<content::DevToolsAgentHost> host =
        content::DevToolsAgentHost::GetOrCreateFor(&GetWebContents());
    if (!host || !host->AttachClient(this)) {
      std::move(reply).Run(nullptr);
      return;
    }
    agent_host_ = std::move(host);
  }
  const int id = next_command_++;
  std::optional<std::string> json = base::WriteJson(base::DictValue()
                                                        .Set("id", id)
                                                        .Set("method", method)
                                                        .Set("params", std::move(params)));
  if (!json) {
    std::move(reply).Run(nullptr);
    return;
  }
  replies_[id] = std::move(reply);
  agent_host_->DispatchProtocolMessage(this, base::as_byte_span(*json));
}

void PageCapture::Detach() {
  replies_.clear();
  if (scoped_refptr<content::DevToolsAgentHost> host = std::move(agent_host_)) {
    host->DetachClient(this);
  }
}

void PageCapture::DispatchProtocolMessage(content::DevToolsAgentHost* agent_host,
                                          base::span<const uint8_t> message) {
  std::optional<base::DictValue> dict = base::JSONReader::ReadDict(
      std::string_view(reinterpret_cast<const char*>(message.data()), message.size()),
      base::JSON_PARSE_RFC);
  std::optional<int> id = dict ? dict->FindInt("id") : std::nullopt;
  if (!id) {
    return;
  }
  auto reply = replies_.find(*id);
  if (reply == replies_.end()) {
    return;
  }
  Reply run = std::move(reply->second);
  replies_.erase(reply);
  std::move(run).Run(dict->FindDict("result"));
}

void PageCapture::AgentHostClosed(content::DevToolsAgentHost* agent_host) {
  agent_host_ = nullptr;
  base::flat_map<int, Reply> replies = std::move(replies_);
  replies_.clear();
  for (auto& [id, reply] : replies) {
    std::move(reply).Run(nullptr);
  }
}

double PageCapture::Zoom() {
  return blink::ZoomLevelToZoomFactor(content::HostZoomMap::GetZoomLevel(&GetWebContents()));
}

WEB_CONTENTS_USER_DATA_KEY_IMPL(PageCapture);

}
