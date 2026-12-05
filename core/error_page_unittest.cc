#include "browser_core/error_page.h"

#include <string>

#include "base/values.h"
#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core {
namespace {

TEST(ErrorPageTest, TheNetErrorPageCarriesChromiumsStringsAsData) {
  base::DictValue strings;
  strings.Set("title", "<script>");
  strings.Set("isOfflineError", true);
  std::string html = ErrorPageHtml(strings);
  EXPECT_NE(html.find("<title>&lt;script&gt;</title>"), std::string::npos);
  EXPECT_NE(html.find("\\u003cscript>"), std::string::npos);
  EXPECT_NE(html.find("mask=\"url(#woven-error-mark)\""), std::string::npos);
  EXPECT_EQ(html.find("Press Space"), std::string::npos);
}

}
}
