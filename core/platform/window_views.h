#ifndef BROWSER_CORE_PLATFORM_WINDOW_VIEWS_H_
#define BROWSER_CORE_PLATFORM_WINDOW_VIEWS_H_

#include <cstddef>
#include <cstdint>
#include <optional>
#include <string>
#include <utility>

#include "base/containers/span.h"
#include "base/functional/callback_forward.h"
#include "base/functional/callback_helpers.h"
#include "base/time/time.h"
#include "ui/gfx/geometry/point_f.h"
#include "ui/gfx/geometry/rect.h"
#include "ui/gfx/native_ui_types.h"

namespace content {
class RenderWidgetHostView;
class WebContents;
}

namespace views {
class NativeWidget;
class Widget;
}

namespace browser_core::platform {

views::NativeWidget* NewNativeWidget(views::Widget* widget,
                                     base::RepeatingClosure leaving_full_screen);

void AddWindowViews(views::Widget* widget, void* ui_view);

void SetLittle(views::Widget* widget, bool little);

struct DockedDevTools {
  gfx::NativeView view;
  gfx::Rect page_frame;
  bool page_under;
};

struct Pane {
  gfx::NativeView page;
  gfx::Rect frame;
  std::optional<DockedDevTools> devtools;
  std::optional<uint32_t> color;
  content::RenderWidgetHostView* widget = nullptr;
};

struct SidePanelPage {
  gfx::NativeView page;
  gfx::Rect frame;
};

void ShowPages(views::Widget* widget,
               base::span<const Pane> panes,
               double corner_radius,
               size_t focused,
               uint32_t ring_color,
               std::optional<SidePanelPage> side_panel);

void ScalePages(views::Widget* widget, double scale);

gfx::PointF LaidOutPagePoint(gfx::NativeView page, const gfx::PointF& point);

void HoldPagesForResize(views::Widget* widget);

bool PagesHeldForResize(views::Widget* widget);

void HidePages(views::Widget* widget);

void ShowPageIn(views::Widget* widget,
                gfx::NativeView page,
                void* view,
                const gfx::Rect& frame,
                double corner_radius,
                base::OnceClosure shown);

bool CanTile();

void ShowTile(content::WebContents* contents,
              void* view,
              const gfx::Rect& frame,
              double corner_radius,
              bool takes_wheel);

void ResizeTilePage(content::WebContents* contents, const gfx::Size& size);

void GiveAgentPageScreenOf(content::WebContents* contents, views::Widget* window);

std::string DescribeTile(content::WebContents* contents);

void EndTile(content::WebContents* contents, bool leaves_window);

void PlacedOutOfTile(content::WebContents* contents);

void ParkTile(content::WebContents* contents);

void HideTile(content::WebContents* contents, bool hidden);

void TilePageChanged(content::WebContents* contents);

void DrawPageIn(views::Widget* widget,
                gfx::NativeView page,
                float scale,
                const gfx::PointF& about,
                float opacity);

void PassPointerThrough(views::Widget* widget);

bool AppIsActive();

base::ScopedClosureRunner WatchOutlineMoves(views::Widget* widget,
                                            base::RepeatingCallback<void(const gfx::Point&)> moved);

std::optional<base::TimeTicks> PointerEventTime();

bool PageDialogsInOwnWindow();

bool FocusSettledOnActivation();

bool KeyboardForPage(views::Widget* widget);

void ReleaseKeyboard(views::Widget* widget);

bool EndKeyboardLoans(views::Widget* widget);

bool OverlayHasKeyboard(views::Widget* widget);

void WhenOverlayLetsGo(views::Widget* widget, base::OnceClosure let_go);

void UITakesKeyboard(views::Widget* widget, bool until_page);

void KeepKeyboard(views::Widget* widget, base::OnceClosure change);

base::ScopedClosureRunner DrawUnseen(views::Widget* widget, gfx::NativeView page);

void StretchOnResize(content::RenderWidgetHostView* view, bool stretch);

std::optional<gfx::Rect> DialogFrame(views::Widget* widget);

std::optional<std::pair<gfx::Rect, gfx::Rect>> DevToolsFrames(views::Widget* widget);

views::Widget* PageDialog(views::Widget* widget);

}

#endif
