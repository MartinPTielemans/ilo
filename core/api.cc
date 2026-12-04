#include <algorithm>
#include <cstdint>
#include <string>

#include "base/functional/bind.h"
#include "base/time/time.h"
#include "browser_core/api_internal.h"
#include "browser_core/host.h"
#include "browser_core/main_delegate.h"
#include "browser_core/profiles.h"
#include "browser_core/public/browser_core.h"
#include "browser_core/tab.h"
#include "browser_core/tab_follow_rule.h"
#include "browser_core/window.h"
#include "build/build_config.h"
#include "chrome/browser/devtools/devtools_window.h"
#include "chrome/browser/download/download_prefs.h"
#include "chrome/browser/lifetime/browser_shutdown.h"
#include "chrome/browser/picture_in_picture/picture_in_picture_window_manager.h"
#include "chrome/browser/profiles/profile.h"
#include "chrome/browser/ui/browser_commands.h"
#include "chrome/browser/ui/browser_window/public/browser_window_interface.h"
#include "chrome/browser/ui/navigator/browser_navigator.h"
#include "chrome/browser/ui/navigator/browser_navigator_params.h"
#include "chrome/browser/ui/navigator/browser_navigator_params_utils.h"
#include "components/tabs/public/tab_interface.h"
#include "components/zoom/page_zoom.h"
#include "components/zoom/zoom_controller.h"
#include "content/public/browser/navigation_controller.h"
#include "content/public/browser/navigation_handle.h"
#include "content/public/browser/render_frame_host.h"
#include "content/public/browser/web_contents.h"
#include "ui/base/clipboard/clipboard.h"
#include "ui/display/screen.h"
#include "ui/gfx/geometry/rect.h"
#include "ui/gfx/geometry/rect_conversions.h"
#include "ui/gfx/geometry/rect_f.h"
#include "ui/views/widget/widget.h"
#include "ui/views/widget/widget_delegate.h"
#include "url/gurl.h"

namespace browser_core::api {

void ClosePictureInPicture(content::WebContents* contents) {
  PictureInPictureWindowManager* manager = PictureInPictureWindowManager::GetInstance();
  if (contents && manager->IsInPictureInPicture() && manager->GetWebContents() == contents) {
    manager->ExitPictureInPicture();
  }
}

gfx::Rect ToRect(bc_rect rect) {
  return gfx::ToEnclosingRect(gfx::RectF(rect.x, rect.y, rect.width, rect.height));
}

views::Widget* OpenWidget(bc_id id) {
  browser_core::Window* window = browser_core::Window::FromId(id);
  views::Widget* widget = window ? window->widget() : nullptr;
  return widget && !widget->IsClosed() ? widget : nullptr;
}

namespace {

bool ContinuesACodepoint(char byte) {
  return (static_cast<unsigned char>(byte) & 0xC0) == 0x80;
}

}

size_t CopyString(const std::string& text, char* to, size_t capacity) {
  if (to && capacity > 0) {
    size_t length = std::min(capacity - 1, text.size());
    while (length > 0 && length < text.size() && ContinuesACodepoint(text[length])) {
      --length;
    }
    std::copy_n(text.begin(), length, to);
    to[length] = '\0';
  }
  return text.size();
}

void SplitMoved(browser_core::Space& space, bc_id id) {
  for (bc_id pane : space.Panes(id)) {
    if (browser_core::Tab* tab = browser_core::Tab::Get(pane)) {
      tab->set_last_seen(base::Time::Now());
      tab->StateChanged();
    }
  }
}

Profile* ProfileOf(const browser_core::Window& window) {
  const browser_core::Space* space = browser_core::Space::FromId(window.space());
  Profile* profile = browser_core::ProfileFor(space ? space->profile() : std::string());
  return space && space->off_the_record() && profile ? browser_core::PrivateProfileOf(profile)
                                                     : profile;
}

int64_t LoadInTab(bc_id id,
                  const GURL& url,
                  ui::PageTransition transition,
                  bool typed_http,
                  bool new_group) {
  content::WebContents* contents = browser_core::Window::PageOf(id);
  tabs::TabInterface* tab = contents ? tabs::TabInterface::MaybeGetFromContents(contents) : nullptr;
  if (!tab) {
    return 0;
  }
  browser_core::Space* space = browser_core::Space::Holding(id);
  if (space && !ui::PageTransitionCoreTypeIs(transition, ui::PAGE_TRANSITION_LINK)) {
    space->ForgetOpeners();
  }
  base::WeakPtr<content::NavigationHandle> started;
  browser_core::Tab::FromWebContents(contents)->Load(url, [&] {
    NavigateParams params(tab->GetBrowserWindowInterface(), url, transition);
    params.disposition = WindowOpenDisposition::CURRENT_TAB;
    params.source_contents = contents;
    params.url_typed_with_http_scheme = typed_http;
    if (!new_group) {
      started = Navigate(&params);
      return;
    }
    content::NavigationController::LoadURLParams load =
        LoadURLParamsFromNavigateParams(contents, &params);
    load.force_new_browsing_instance = true;
    started = contents->GetController().LoadURLWithParams(load);
  });
  return started ? started->GetNavigationId() : 0;
}

bool FollowInTab(bc_id id, const GURL& url, bool new_group, int64_t* load) {
  if (!browser_core::tab_follow::MayLoad(url) || !browser_core::Window::PageOf(id)) {
    return false;
  }
  const int64_t started =
      LoadInTab(id, url, browser_core::tab_follow::kTransition, false, new_group);
  if (load) {
    *load = started;
  }
  return true;
}

Profile* LoadedProfile(bc_id profile_id) {
  const std::string dir = browser_core::ProfileDir(profile_id);
  Profile* profile = dir.empty() ? nullptr : browser_core::ProfileFor(dir);
  return profile && browser_core::DirOf(profile) == dir ? profile : nullptr;
}

GURL PageUrlOf(bc_id id) {
  const browser_core::Tab* tab = browser_core::Tab::Get(id);
  return tab ? tab->Url() : GURL();
}

}

int bc_main(int argc, const char** argv, const bc_host* host) {
  return browser_core::Run(argc, argv, browser_core::CopyHost(host));
}

void bc_quit(void) {
  browser_core::Quit();
}

void bc_restart(void) {
  browser_core::Restart();
}

bool bc_quitting(void) {
  return browser_shutdown::IsTryingToQuit();
}
