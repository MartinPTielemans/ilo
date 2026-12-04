#include "browser_core/typed_http.h"

#include <cstdint>
#include <string>
#include <vector>

#include "testing/gtest/include/gtest/gtest.h"
#include "url/gurl.h"

namespace browser_core {
namespace {

TEST(TypedHttp, AnHttpAddressWrittenOutIsKept) {
  EXPECT_TRUE(TypedHttp("http://example.com", GURL("http://example.com/")));
  EXPECT_TRUE(TypedHttp("  HTTP://Example.com/a?b ", GURL("http://example.com/a?b")));
  EXPECT_TRUE(TypedHttp("http://203.0.113.5:8080/", GURL("http://203.0.113.5:8080/")));
}

TEST(TypedHttp, AHostWithoutASchemeIsntAChoiceOfHttp) {
  EXPECT_FALSE(TypedHttp("example.com", GURL("http://example.com/")));
  EXPECT_FALSE(TypedHttp("", GURL("http://example.com/")));
}

TEST(TypedHttp, OnlyTheAddressTypedNotASuggestionStartingWithIt) {
  EXPECT_FALSE(TypedHttp("http://example.com", GURL("http://example.com/page")));
  EXPECT_FALSE(TypedHttp("http://exam", GURL("http://example.com/")));
}

TEST(TypedHttp, HttpsAndOtherSchemesAreUntouched) {
  EXPECT_FALSE(TypedHttp("https://example.com", GURL("https://example.com/")));
  EXPECT_FALSE(TypedHttp("http://example.com", GURL("https://example.com/")));
  EXPECT_FALSE(TypedHttp("ftp://example.com", GURL("ftp://example.com/")));
}

class Dice {
 public:
  explicit Dice(uint64_t seed) : seed_(seed) {}

  uint64_t Next() {
    uint64_t z = (seed_ += 0x9e3779b97f4a7c15u);
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9u;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebu;
    return z ^ (z >> 31);
  }

  size_t Below(size_t n) { return n ? static_cast<size_t>(Next() % n) : 0; }

  template <typename T>
  const T& Pick(const std::vector<T>& from) {
    return from[Below(from.size())];
  }

 private:
  uint64_t seed_;
};

const std::vector<std::string>& Around() {
  static const std::vector<std::string> around = {"", " ", "\t", "\n", "\r", "\f", "\v", "  \t"};
  return around;
}

std::string Typed(Dice& dice) {
  static const std::vector<std::string> kSchemes = {
      "http", "HTTP", "hTtP", "https", "ftp", "ws", "file", "about", "data", "javascript",
      "chrome", "blob:http", "filesystem:http", "view-source:http", "", "htt", "http2", "h ttp"};
  static const std::vector<std::string> kSeparators = {"://", ":", ":/", ":///", "//", "",
                                                       ":\\\\", ":\\/"};
  static const std::vector<std::string> kHosts = {
      "example.com", "EXAMPLE.com", "example.com.", "203.0.113.5", "0xcb.0.113.5", "3405803781",
      "[2001:db8::1]", "[2001:DB8:0::1]", "[::ffff:203.0.113.5]", "localhost", "xn--bcher-kva.ch",
      "b\xc3\xbc" "cher.ch", "a b", "%65xample.com", "", "user:pw@example.com", "@", "@example.com",
      "[", "]", "exa\tmple.com", "\xe2\x80\x8b" "x.com", "\xff\xfe", "example.com\\evil"};
  static const std::vector<std::string> kPorts = {"", ":", ":80", ":0080", ":443", ":8080",
                                                  ":0", ":65535", ":65536", ":-1", ":x"};
  static const std::vector<std::string> kPaths = {"", "/", "/a", "/A", "/a/../b", "/./",
                                                  "//", "/%7e", "/~", "/a b", "/\xc3\xa9", "/%"};
  static const std::vector<std::string> kQueries = {"", "?", "?b", "?a=1&b=2", "?%20", "? "};
  static const std::vector<std::string> kFragments = {"", "#", "#top", "# x"};
  if (dice.Below(8) == 0) {
    std::string bytes;
    const size_t length = dice.Below(24);
    for (size_t i = 0; i < length; ++i) {
      bytes.push_back(static_cast<char>(dice.Below(256)));
    }
    return bytes;
  }
  return dice.Pick(Around()) + dice.Pick(kSchemes) + dice.Pick(kSeparators) + dice.Pick(kHosts) +
         dice.Pick(kPorts) + dice.Pick(kPaths) + dice.Pick(kQueries) + dice.Pick(kFragments) +
         dice.Pick(Around());
}

std::string Trimmed(const std::string& typed) {
  const size_t first = typed.find_first_not_of(" \t\n\r\f\v");
  if (first == std::string::npos) {
    return "";
  }
  return typed.substr(first, typed.find_last_not_of(" \t\n\r\f\v") - first + 1);
}

TEST(TypedHttp, AnAddressIsKeptAsHttpOnlyWhenItIsTheValidHttpUrlTyped) {
  Dice dice(1);
  size_t kept = 0;
  size_t other_schemes = 0;
  for (int i = 0; i < 40000; ++i) {
    const std::string typed = Typed(dice);
    const GURL written(Trimmed(typed));
    const GURL candidates[] = {written, GURL(typed), GURL(Typed(dice)), GURL(),
                               GURL("http://example.com/"), GURL(written.possibly_invalid_spec())};
    for (const GURL& url : candidates) {
      const bool http = TypedHttp(typed, url);
      EXPECT_EQ(http, written.is_valid() && written.SchemeIs("http") && url.is_valid() &&
                          url.spec() == written.spec())
          << typed << url.possibly_invalid_spec();
      if (http) {
        ++kept;
        EXPECT_TRUE(url.SchemeIs("http"));
        EXPECT_TRUE(TypedHttp(url.spec(), url));
      } else if (url.is_valid() && !url.SchemeIs("http")) {
        ++other_schemes;
      }
      if (url.is_valid() && !url.SchemeIs("http")) {
        EXPECT_FALSE(http) << typed << url.spec();
      }
    }
  }
  EXPECT_GT(kept, 2000u);
  EXPECT_GT(other_schemes, 2000u);
}

TEST(TypedHttp, EveryHttpUrlWrittenOutAgainIsKeptAndEveryOtherIsNot) {
  Dice dice(2);
  size_t http = 0;
  for (int i = 0; i < 40000; ++i) {
    const GURL url(Typed(dice));
    if (!url.is_valid()) {
      continue;
    }
    EXPECT_EQ(TypedHttp(url.spec(), url), url.SchemeIs("http")) << url.spec();
    http += url.SchemeIs("http");
  }
  EXPECT_GT(http, 2000u);
}

TEST(TypedHttp, SpacesAroundWhatIsTypedChangeNothing) {
  Dice dice(3);
  for (int i = 0; i < 20000; ++i) {
    const std::string typed = Trimmed(Typed(dice));
    const GURL url(typed);
    const bool bare = TypedHttp(typed, url);
    for (const std::string& before : Around()) {
      for (const std::string& after : Around()) {
        EXPECT_EQ(TypedHttp(before + typed + after, url), bare) << typed;
      }
    }
  }
}

TEST(TypedHttp, WhatIsTypedChoosesHttpForAtMostOneAddress) {
  Dice dice(4);
  std::vector<std::string> typed;
  std::vector<GURL> urls;
  for (int i = 0; i < 1500; ++i) {
    typed.push_back(Typed(dice));
    urls.emplace_back(Trimmed(typed.back()));
  }
  size_t chosen_any = 0;
  for (const std::string& each : typed) {
    std::string chosen;
    for (const GURL& url : urls) {
      if (TypedHttp(each, url)) {
        if (!chosen.empty()) {
          EXPECT_EQ(chosen, url.spec()) << each;
        }
        chosen = url.spec();
      }
    }
    chosen_any += !chosen.empty();
  }
  EXPECT_GT(chosen_any, 50u);
}

}
}
