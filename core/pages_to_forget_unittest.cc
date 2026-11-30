#include "browser_core/pages_to_forget.h"

#include <set>

#include "testing/gtest/include/gtest/gtest.h"
#include "url/gurl.h"
#include "url/origin.h"

namespace browser_core {
namespace {

TEST(PagesToForgetTest, EachHopIsNotedWithItsOriginOnce) {
  PagesToForget pages;
  pages.Asked(GURL("https://claude.com/cai/oauth/authorize?state=s"));
  pages.Asked(GURL("http://localhost:54545/callback?code=c&state=s"));
  pages.Asked(GURL("https://claude.com/oauth/code/success"));
  pages.Asked(GURL("https://claude.com/oauth/code/success"));
  EXPECT_EQ(pages.pages().size(), 3u);
  EXPECT_EQ(pages.origins().size(), 2u);
  EXPECT_TRUE(pages.pages().contains(GURL("http://localhost:54545/callback?code=c&state=s")));
  EXPECT_TRUE(pages.origins().contains(url::Origin::Create(GURL("http://localhost:54545"))));
}

TEST(PagesToForgetTest, OnlyWebPagesAreNotedAsNeitherHistoryNorTheCacheKeepsOthers) {
  PagesToForget pages;
  pages.Asked(GURL("about:blank"));
  pages.Asked(GURL("chrome://newtab"));
  pages.Asked(GURL());
  EXPECT_TRUE(pages.pages().empty());
  EXPECT_TRUE(pages.origins().empty());
}

TEST(PagesToForgetTest, EachNavigationIsNotedOnceAndNoneForNoEntry) {
  PagesToForget pages;
  pages.Kept(7);
  pages.Kept(7);
  pages.Kept(0);
  pages.Kept(8);
  EXPECT_EQ(pages.navigations(), (std::set<int>{7, 8}));
}

}
}
