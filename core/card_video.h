#ifndef BROWSER_CORE_CARD_VIDEO_H_
#define BROWSER_CORE_CARD_VIDEO_H_

#include <memory>

#include "base/functional/callback_forward.h"
#include "browser_core/public/browser_core.h"

namespace content {
class VideoOverlayWindow;
class VideoPictureInPictureWindowController;
class WebContents;
}

namespace gfx {
class Rect;
}

namespace browser_core {

using ChromeVideoWindow = base::OnceCallback<std::unique_ptr<content::VideoOverlayWindow>()>;

std::unique_ptr<content::VideoOverlayWindow> NewVideoWindow(
    content::VideoPictureInPictureWindowController* controller,
    ChromeVideoWindow chrome);

void ShowCardVideo(bc_id tab, bc_id window, const gfx::Rect& frame, double corner_radius);

bool CardCanShowVideo(content::WebContents* contents);

bool CardShowsVideo(content::WebContents* contents);

void EndCardVideo(bc_id tab);

bool FloatCardVideo(content::WebContents* contents);

}

#endif
