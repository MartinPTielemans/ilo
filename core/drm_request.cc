#include "browser_core/drm_request.h"

#include <stdio.h>

#include <set>
#include <string>
#include <string_view>
#include <utility>

#include "base/functional/bind.h"
#include "base/memory/weak_ptr.h"
#include "base/strings/string_util.h"
#include "base/task/single_thread_task_runner.h"
#include "base/time/time.h"
#include "browser_core/ad_block.h"
#include "browser_core/drm_request.mojom.h"
#include "browser_core/host.h"
#include "browser_core/protected_move_rule.h"
#include "browser_core/session.h"
#include "browser_core/system_engine.h"
#include "browser_core/tab.h"
#include "browser_core/widevine.h"
#include "chrome/browser/media/webrtc/media_capture_devices_dispatcher.h"
#include "chrome/browser/media/webrtc/media_stream_capture_indicator.h"
#include "chrome/browser/profiles/profile.h"
#include "components/performance_manager/public/graph/page_node.h"
#include "components/performance_manager/public/performance_manager.h"
#include "content/public/browser/document_service.h"
#include "content/public/browser/page.h"
#include "content/public/browser/web_contents.h"
#include "content/public/browser/web_contents_observer.h"
#include "content/public/browser/web_contents_user_data.h"
#include "mojo/public/cpp/bindings/pending_receiver.h"
#include "net/base/registry_controlled_domains/registry_controlled_domain.h"
#include "url/gurl.h"
#include "url/origin.h"

namespace browser_core {

namespace {

constexpr size_t kLongestKeySystem = 128;

std::string_view SystemOf(std::string_view key_system) {
  if (key_system.size() > kLongestKeySystem) {
    return {};
  }
  if (key_system == "com.widevine.alpha") {
    return "com.widevine.alpha";
  }
  if (base::StartsWith(key_system, "com.microsoft.playready")) {
    return "com.microsoft.playready";
  }
  return {};
}

bool CanPlay(std::string_view system) {
  return system == "com.widevine.alpha" && widevine::Loaded();
}

bool SameSite(const GURL& a, const GURL& b) {
  return net::registry_controlled_domains::SameDomainOrHost(
      a, b, net::registry_controlled_domains::INCLUDE_PRIVATE_REGISTRIES);
}

bool HadUserEdits(content::WebContents* contents) {
  base::WeakPtr<performance_manager::PageNode> page =
      performance_manager::PerformanceManager::GetPrimaryPageNodeForWebContents(contents);
  return page && page->HadUserEdits();
}

bool Capturing(content::WebContents* contents) {
  const scoped_refptr<MediaStreamCaptureIndicator> capture =
      MediaCaptureDevicesDispatcher::GetInstance()->GetMediaStreamCaptureIndicator();
  return capture->IsCapturingUserMedia(contents) || capture->IsCapturingTab(contents) ||
         capture->IsCapturingWindow(contents) || capture->IsCapturingDisplay(contents);
}

ProtectedAsk AskOf(content::RenderFrameHost& frame, Tab& tab, content::WebContents* contents) {
  const GURL& url = contents->GetLastCommittedURL();
  Profile* profile = Profile::FromBrowserContext(contents->GetBrowserContext());
  const bc_id id = Tab::IdOf(contents);
  ProtectedAsk ask = {
      .now = base::TimeTicks::Now(),
      .allowed = url.SchemeIsHTTPOrHTTPS() && system_engine::Allowed(id),
      .preview = system_engine::Previewing(id),
      .kept_in_chromium = system_engine::KeptInChromium(profile, url),
      .own_site = net::registry_controlled_domains::SameDomainOrHost(
          frame.GetLastCommittedOrigin(), url::Origin::Create(url),
          net::registry_controlled_domains::INCLUDE_PRIVATE_REGISTRIES),
      .typed = HadUserEdits(contents),
      .asks_before_leaving = tab.AsksBeforeLeaving(),
      .capturing = Capturing(contents),
  };
  tab.presses().Fill(frame.GetPageUkmSourceId(), ask);
  return ask;
}

const char* MovedNote(content::WebContents* contents) {
  return UserSettings().ad_blocking &&
                 !AdBlockingOffAt(contents->GetBrowserContext(), contents->GetLastCommittedURL())
             ? "moved-ad-blocking"
             : "moved";
}

class Unsupported : public content::WebContentsObserver,
                    public content::WebContentsUserData<Unsupported> {
 public:
  Unsupported(const Unsupported&) = delete;
  Unsupported& operator=(const Unsupported&) = delete;
  ~Unsupported() override = default;

  void Asked(const std::string& shown) {
    const GURL& url = web_contents()->GetLastCommittedURL();
    if (NoteClosed(url) || (!played_at_.is_empty() && SameSite(url, played_at_)) ||
        !asked_.insert(shown).second) {
      return;
    }
    if (shown_.empty()) {
      shown_at_ = web_contents()->GetLastCommittedURL();
    }
    shown_ = shown;
    Changed();
  }

  void Move() {
    base::SingleThreadTaskRunner::GetCurrentDefault()->PostTask(
        FROM_HERE, base::BindOnce(&Unsupported::Moving, weak_factory_.GetWeakPtr(),
                                  web_contents()->GetLastCommittedURL()));
  }

  void SystemPageCommitted() {
    if (moved_ && ++moved_commits_ > 1) {
      Forget();
    }
  }

  bool shown() const { return !shown_.empty(); }

  bool NoteClosed(const GURL& url) {
    return system_engine::NoteClosed(
        Profile::FromBrowserContext(web_contents()->GetBrowserContext()), url);
  }

  void Closed() {
    if (shown() && NoteClosed(shown_at_)) {
      Forget();
    }
  }

  void Played() {
    played_at_ = web_contents()->GetLastCommittedURL();
    Forget();
  }

  void Forget() {
    asked_.clear();
    moved_ = false;
    if (!shown_.empty()) {
      shown_.clear();
      Changed();
    }
  }

 private:
  friend class content::WebContentsUserData<Unsupported>;

  explicit Unsupported(content::WebContents* contents)
      : content::WebContentsObserver(contents),
        content::WebContentsUserData<Unsupported>(*contents) {}

  void Moving(const GURL& url) {
    Tab* tab = Tab::FromWebContents(web_contents());
    if (!tab || tab->system_page() || web_contents()->GetLastCommittedURL() != url) {
      return;
    }
    const char* note = MovedNote(web_contents());
    if (!tab->UseSystemEngine(url)) {
      return;
    }
    Profile* profile = Profile::FromBrowserContext(web_contents()->GetBrowserContext());
    if (!profile->IsOffTheRecord()) {
      system_engine::Remember(profile, url);
    }
    fprintf(stderr, "browser: tab %llu moved to the system's engine on the user's press\n",
            static_cast<unsigned long long>(Tab::IdOf(web_contents())));
    asked_.clear();
    shown_at_ = url;
    shown_ = note;
    moved_ = true;
    moved_commits_ = 0;
    Changed();
  }

  void PrimaryPageChanged(content::Page& page) override {
    if (moved_) {
      Forget();
      return;
    }
    asked_.clear();
    const GURL& now = page.GetMainDocument().GetLastCommittedURL();
    if (!played_at_.is_empty() && !SameSite(now, played_at_)) {
      played_at_ = GURL();
    }
    if (shown_.empty()) {
      return;
    }
    if (!SameSite(now, shown_at_)) {
      shown_.clear();
      Changed();
    }
  }

  void Changed() {
    base::SingleThreadTaskRunner::GetCurrentDefault()->PostTask(
        FROM_HERE, base::BindOnce(&Unsupported::Report, weak_factory_.GetWeakPtr()));
  }

  void Report() {
    if (told_ == shown_ || !Host().tab_media_unsupported) {
      return;
    }
    told_ = shown_;
    Host().tab_media_unsupported(Host().context, Tab::IdOf(web_contents()), shown_.c_str());
  }

  std::set<std::string> asked_;
  std::string shown_;
  GURL shown_at_;
  GURL played_at_;
  bool moved_ = false;
  int moved_commits_ = 0;
  std::string told_;
  base::WeakPtrFactory<Unsupported> weak_factory_{this};

  WEB_CONTENTS_USER_DATA_KEY_DECL();
};

WEB_CONTENTS_USER_DATA_KEY_IMPL(Unsupported);

class DrmRequest final : public content::DocumentService<mojom::DrmRequest> {
 public:
  static void Bind(content::RenderFrameHost* frame,
                   mojo::PendingReceiver<mojom::DrmRequest> receiver) {
    new DrmRequest(*frame, std::move(receiver));
  }

  ~DrmRequest() override = default;

 private:
  DrmRequest(content::RenderFrameHost& frame, mojo::PendingReceiver<mojom::DrmRequest> receiver)
      : content::DocumentService<mojom::DrmRequest>(frame, std::move(receiver)) {}

  void KeySystemAnswered(const std::string& key_system, bool granted) override {
    content::RenderFrameHost& frame = render_frame_host();
    if (!frame.GetPage().IsPrimary()) {
      return;
    }
    const std::string_view system = SystemOf(key_system);
    content::WebContents* contents = content::WebContents::FromRenderFrameHost(&frame);
    if (system.empty() || !contents) {
      return;
    }
    if (granted) {
      Unsupported::GetOrCreateForWebContents(contents)->Played();
      return;
    }
    Tab* tab = Tab::FromWebContents(contents);
    if (CanPlay(system) || !tab) {
      return;
    }
    Unsupported* unsupported = Unsupported::GetOrCreateForWebContents(contents);
    switch (AnswerProtectedAsk(AskOf(frame, *tab, contents))) {
      case ProtectedAnswer::kNote:
        unsupported->Asked(std::string(system));
        break;
      case ProtectedAnswer::kMove:
        unsupported->Move();
        break;
      case ProtectedAnswer::kAskTyped:
        unsupported->Asked("typed");
        break;
      case ProtectedAnswer::kAskCapturing:
        unsupported->Asked("capturing");
        break;
    }
  }
};

}

void PopulateFrameBinders(mojo::BinderMapWithContext<content::RenderFrameHost*>* map) {
  map->Add<mojom::DrmRequest>(&DrmRequest::Bind);
}

void ForgetMediaUnsupported(content::WebContents* contents) {
  if (Unsupported* unsupported = Unsupported::FromWebContents(contents)) {
    unsupported->Forget();
  }
}

void MovedPageCommitted(content::WebContents* contents) {
  if (Unsupported* unsupported = Unsupported::FromWebContents(contents)) {
    unsupported->SystemPageCommitted();
  }
}

bool MediaUnsupported(content::WebContents* contents) {
  Unsupported* unsupported = Unsupported::FromWebContents(contents);
  return unsupported && unsupported->shown();
}

void CloseMediaNote(content::WebContents* contents) {
  system_engine::CloseNote(Profile::FromBrowserContext(contents->GetBrowserContext()),
                           Tab::PageUrl(contents));
  for (content::WebContents* each : Tab::Pages()) {
    if (Unsupported* unsupported = Unsupported::FromWebContents(each)) {
      unsupported->Closed();
    }
  }
}

}
