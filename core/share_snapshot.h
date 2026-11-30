#ifndef BROWSER_CORE_SHARE_SNAPSHOT_H_
#define BROWSER_CORE_SHARE_SNAPSHOT_H_

#include <array>
#include <cstddef>
#include <cstdint>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "base/containers/span.h"
#include "url/gurl.h"

namespace browser_core {

inline constexpr size_t kShareBlobCap = 1 << 20;
inline constexpr size_t kShareInflatedCap = 4 << 20;
inline constexpr size_t kShareItemCap = 5000;
inline constexpr int kShareDepthCap = 8;
inline constexpr size_t kShareTitleCap = 1024;
inline constexpr size_t kShareAddressCap = 8 * 1024;
inline constexpr size_t kShareFaviconCap = 4 * 1024;
inline constexpr size_t kShareIconCap = 32;

struct ShareItem {
  ShareItem();
  ShareItem(const ShareItem&);
  ShareItem(ShareItem&&);
  ShareItem& operator=(const ShareItem&);
  ShareItem& operator=(ShareItem&&);
  ~ShareItem();

  std::string title;
  GURL url;
  std::string favicon;
  bool folder = false;
  std::vector<ShareItem> items;
};

struct ShareSnapshot {
  ShareSnapshot();
  ShareSnapshot(const ShareSnapshot&);
  ShareSnapshot(ShareSnapshot&&);
  ShareSnapshot& operator=(const ShareSnapshot&);
  ShareSnapshot& operator=(ShareSnapshot&&);
  ~ShareSnapshot();

  int kind = 0;
  std::string title;
  std::optional<uint32_t> color;
  std::string icon;
  int64_t made = 0;
  std::vector<ShareItem> items;
};

struct ShareLink {
  std::string id;
  std::array<uint8_t, 32> key{};
};

ShareLink NewShareLink();

std::optional<ShareLink> ShareLinkOf(const GURL& url);

GURL ShareLinkUrl(const GURL& server, const ShareLink& link);

struct ShareCounts {
  size_t tabs = 0;
  size_t folders = 0;
};
ShareCounts CountShare(const std::vector<ShareItem>& items);

bool ShareTakes(const GURL& url);
GURL ShareAddress(const GURL& url);

struct SealedShare {
  SealedShare();
  SealedShare(const SealedShare&);
  SealedShare(SealedShare&&);
  SealedShare& operator=(const SealedShare&);
  SealedShare& operator=(SealedShare&&);
  ~SealedShare();

  std::vector<uint8_t> blob;
  bool favicons = false;
};

std::optional<SealedShare> SealShare(const ShareSnapshot& snapshot,
                                     const ShareLink& link,
                                     size_t cap,
                                     bool favicons = true);

enum class ShareRefusal {
  kTooBig,
  kNewer,
  kKey,
};

struct ShareOpened {
  std::optional<ShareSnapshot> snapshot;
  ShareRefusal refusal = ShareRefusal::kKey;
};
ShareOpened OpenShare(base::span<const uint8_t> blob, const ShareLink& link);

std::string SharePage(const ShareSnapshot& snapshot, std::string_view host);

std::string ShareRefusedPage(bool gone, std::optional<ShareRefusal> refusal);

}

#endif
