#ifndef BROWSER_CORE_PLATFORM_FOCUS_RING_AURA_H_
#define BROWSER_CORE_PLATFORM_FOCUS_RING_AURA_H_

#include <cstdint>
#include <memory>
#include <optional>

#include "third_party/skia/include/core/SkColor.h"
#include "ui/compositor/layer.h"
#include "ui/compositor/layer_delegate.h"
#include "ui/gfx/geometry/rect.h"

namespace aura {
class Window;
}

namespace views {
class Widget;
}

namespace browser_core::platform {

class FocusRing : public ui::LayerDelegate {
 public:
  FocusRing();
  FocusRing(const FocusRing&) = delete;
  FocusRing& operator=(const FocusRing&) = delete;
  ~FocusRing() override;

  void Show(aura::Window* holder, uint32_t color, float radius);
  void Hide();
  void Fit();
  bool In(const aura::Window* holder) const;

 private:
  void OnPaintLayer(const ui::PaintContext& context) override;
  void OnDeviceScaleFactorChanged(float old_scale, float new_scale) override {}

  std::unique_ptr<ui::Layer> layer_ = ui::Layer::Create(ui::LAYER_TEXTURED);
  SkColor color_ = SK_ColorTRANSPARENT;
  float radius_ = 0;
};

std::optional<gfx::Rect> FocusRingFrame(views::Widget* widget);

}

#endif
