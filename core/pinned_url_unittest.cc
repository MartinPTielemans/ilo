#include "browser_core/pinned_url.h"

#include "testing/gtest/include/gtest/gtest.h"
#include "url/gurl.h"

namespace browser_core {
namespace {

constexpr char kPinned[] = "https://mail.example.org/";
constexpr char kLanded[] = "https://mail.example.org/u/0/inbox";
constexpr char kSignIn[] = "https://accounts.example.org/signin?continue=mail";
constexpr char kElsewhere[] = "https://example.org/news";

bool Home(const char* url, const char* requested) {
  return AtPinnedUrl(GURL(kPinned), GURL(url), GURL(requested));
}

TEST(PinnedUrl, AtThePinnedUrlIsHome) {
  EXPECT_TRUE(Home(kPinned, kPinned));
}

TEST(PinnedUrl, WhereThePinnedUrlRedirectsIsHome) {
  EXPECT_TRUE(Home(kLanded, kPinned));
  EXPECT_TRUE(Home(kSignIn, kPinned));
}

TEST(PinnedUrl, TheRedirectsPageReachedAnotherWayIsAway) {
  EXPECT_FALSE(Home(kLanded, kLanded));
}

TEST(PinnedUrl, GoneElsewhereIsAwayAndBackIsHome) {
  EXPECT_FALSE(Home(kElsewhere, kElsewhere));
  EXPECT_FALSE(Home(kLanded, kElsewhere));
  EXPECT_TRUE(Home(kLanded, kPinned));
  EXPECT_TRUE(Home(kPinned, kPinned));
}

TEST(PinnedUrl, APageThatReplacedItsOwnAddressIsStillHome) {
  EXPECT_TRUE(Home("https://mail.example.org/#inbox", kPinned));
}

TEST(PinnedUrl, NoPinnedUrlOrNoPageIsNeverHome) {
  EXPECT_FALSE(AtPinnedUrl(GURL(), GURL(), GURL()));
  EXPECT_FALSE(AtPinnedUrl(GURL(), GURL(kPinned), GURL(kPinned)));
  EXPECT_FALSE(Home("", ""));
}

}
}
