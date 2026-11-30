#ifndef BROWSER_CORE_PLATFORM_SYSTEM_PAGE_H_
#define BROWSER_CORE_PLATFORM_SYSTEM_PAGE_H_

#include <cstdint>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "base/functional/callback_forward.h"
#include "base/time/time.h"
#include "browser_core/quit_stores_wait.h"
#include "net/cookies/canonical_cookie.h"
#include "ui/gfx/native_ui_types.h"
#include "url/gurl.h"
#include "url/origin.h"

namespace input {
struct NativeWebKeyboardEvent;
}

namespace browser_core::platform {

enum class SiteData { kCookies, kCache, kAll };

struct SystemMedia {
  bool has = false;
  bool playing = false;
  std::u16string title;
  std::u16string artist;
  bool named = false;
};

enum class MediaAction { kPlay, kPause, kNext, kPrevious };

struct SystemStore {
  std::string id;
  bool persistent;
};

using StorageItems = std::map<std::u16string, std::u16string>;
using StorageByOrigin = std::map<url::Origin, StorageItems>;

inline bool HostOfSite(std::string_view host, std::string_view site) {
  return host == site || (host.size() > site.size() && host.ends_with(site) &&
                          host[host.size() - site.size() - 1] == '.');
}

class SystemPage {
 public:
  class Delegate {
   public:
    virtual void SystemPageChanged() = 0;
    virtual void SystemPageCommitted() = 0;
    virtual void SystemPageLoaded() = 0;
    virtual void SystemPageLeft(const GURL& url) = 0;
    virtual void SystemPageOpen(const GURL& url) = 0;
    virtual bool SystemPageKey(const input::NativeWebKeyboardEvent& event,
                               bool before_page,
                               bool editing) = 0;
    virtual bool SystemPageFocusLeft(bool reverse) = 0;
    virtual void SystemPageClicked() = 0;
    virtual void SystemPageOutputRestricted() = 0;
    virtual void SystemPageIcon(const GURL& icon_url, std::vector<uint8_t> bytes) = 0;

   protected:
    virtual ~Delegate() = default;
  };

  static bool Available();
  static std::unique_ptr<SystemPage> Create(const SystemStore& store,
                                            const GURL& url,
                                            Delegate* delegate);
  static void SetCookies(const SystemStore& store,
                         const std::vector<net::CanonicalCookie>& cookies,
                         base::OnceCallback<void(size_t)> done);
  static void GetCookies(const SystemStore& store,
                         const std::string& site,
                         base::OnceCallback<void(std::vector<net::CanonicalCookie>)> done);
  static void DeleteStore(const std::string& id, base::OnceCallback<void(bool deleted)> done);
  static void ListStores(base::OnceCallback<void(std::vector<std::string>)> done);
  static void ReleaseStore(const std::string& id);
  static void ClearSite(const SystemStore& store,
                        const std::string& domain,
                        SiteData what,
                        base::OnceClosure done);
  static void ClearSince(const SystemStore& store,
                         base::Time begin,
                         SiteData what,
                         base::OnceClosure done);
  static void WriteStores(base::OnceCallback<void(StoresWritten)> done);

  SystemPage(const SystemPage&) = delete;
  SystemPage& operator=(const SystemPage&) = delete;
  virtual ~SystemPage() = default;

  virtual gfx::NativeView view() = 0;
  virtual void Focus() = 0;
  virtual void FocusEnd(bool last) = 0;

  virtual void Start(StorageByOrigin storage) = 0;
  virtual void GetStorage(base::OnceCallback<void(url::Origin, StorageItems)> done) = 0;

  virtual void Snapshot(base::OnceCallback<void(std::optional<std::vector<uint8_t>>)> done) = 0;

  virtual GURL url() = 0;
  virtual std::u16string title() = 0;
  virtual bool loading() = 0;
  virtual bool can_go_back() = 0;
  virtual bool can_go_forward() = 0;
  virtual bool secure() = 0;
  virtual bool audible() = 0;
  virtual bool muted() = 0;
  virtual SystemMedia media() = 0;

  virtual void Load(const GURL& url) = 0;
  virtual void GoBack() = 0;
  virtual void GoForward() = 0;
  virtual void Reload(bool bypass_cache) = 0;
  virtual void Stop() = 0;
  virtual void SetMuted(bool muted) = 0;
  virtual void Media(MediaAction action) = 0;

 protected:
  SystemPage() = default;
};

}

#endif
