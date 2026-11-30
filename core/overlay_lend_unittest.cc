#include "browser_core/overlay_lend.h"

#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core {
namespace {

using Goes = OverlayLend::Goes;

constexpr uint64_t kTab = 1;
constexpr uint64_t kBoard = 2;

bool Open(uint64_t) {
  return true;
}

enum class Keyboard { kOverlay, kUI, kPage };

struct Window {
  void Take() {
    lend.Take(selected);
    keyboard = Keyboard::kOverlay;
  }
  void Ask() {
    lend.UIAsked();
    keyboard = Keyboard::kUI;
  }
  void GivePage() {
    lend.PageAsked();
    if (keyboard != Keyboard::kOverlay) {
      keyboard = Keyboard::kPage;
    }
  }
  void LetGo() {
    switch (lend.LetGo(selected, true, Open)) {
      case Goes::kToPage:
        keyboard = Keyboard::kPage;
        break;
      case Goes::kToUI:
        keyboard = Keyboard::kUI;
        break;
      case Goes::kBack:
        keyboard = lent_by;
        break;
    }
  }

  OverlayLend lend;
  uint64_t selected = kTab;
  Keyboard lent_by = Keyboard::kPage;
  Keyboard keyboard = Keyboard::kPage;
};

TEST(OverlayLend, TheUIKeepsWhatItAskedForAsTheLetGoComesAfter) {
  Window window;
  window.Take();
  window.selected = kBoard;
  window.Ask();
  window.LetGo();
  EXPECT_EQ(window.keyboard, Keyboard::kUI);
}

TEST(OverlayLend, TheUIKeepsWhatItAskedForAsTheLetGoComesFirst) {
  Window window;
  window.Take();
  window.selected = kBoard;
  window.LetGo();
  window.Ask();
  EXPECT_EQ(window.keyboard, Keyboard::kUI);
}

TEST(OverlayLend, AnotherTabShownGivesItsPageTheKeyboard) {
  Window window;
  window.lent_by = Keyboard::kUI;
  window.Take();
  window.selected = kBoard;
  window.LetGo();
  EXPECT_EQ(window.keyboard, Keyboard::kPage);
}

TEST(OverlayLend, TheSameTabGivesItBack) {
  Window window;
  window.lent_by = Keyboard::kUI;
  window.Take();
  window.LetGo();
  EXPECT_EQ(window.keyboard, Keyboard::kUI);
}

TEST(OverlayLend, AnAskBeforeTheLendDoesntCount) {
  Window window;
  window.Ask();
  window.Take();
  window.selected = kBoard;
  window.LetGo();
  EXPECT_EQ(window.keyboard, Keyboard::kPage);
}

TEST(OverlayLend, AnAskCountsForItsLendAlone) {
  Window window;
  window.Take();
  window.Ask();
  window.LetGo();
  window.Take();
  window.selected = kBoard;
  window.LetGo();
  EXPECT_EQ(window.keyboard, Keyboard::kPage);
}

TEST(OverlayLend, APressOnATabsRowGivesItsPageTheKeyboard) {
  Window window;
  window.lent_by = Keyboard::kUI;
  window.Take();
  window.Ask();
  window.selected = kBoard;
  window.GivePage();
  window.LetGo();
  EXPECT_EQ(window.keyboard, Keyboard::kPage);
}

TEST(OverlayLend, APressOnTheShownTabsRowGivesItsPageTheKeyboardBack) {
  Window window;
  window.Take();
  window.Ask();
  window.GivePage();
  window.LetGo();
  EXPECT_EQ(window.keyboard, Keyboard::kPage);
}

TEST(OverlayLend, TheUIsAskAfterThePagesCounts) {
  Window window;
  window.Take();
  window.selected = kBoard;
  window.GivePage();
  window.Ask();
  window.LetGo();
  EXPECT_EQ(window.keyboard, Keyboard::kUI);
}

TEST(OverlayLend, AnAskWithNoLendDoesntCountForALetGoWithNoTake) {
  OverlayLend lend;
  lend.Take(kTab);
  lend.LetGo(kTab, true, Open);
  lend.UIAsked();
  EXPECT_EQ(lend.LetGo(kBoard, true, Open), Goes::kToPage);
}

TEST(OverlayLend, ALendTakenWithNoTabSelectedCountsTheAsk) {
  OverlayLend lend;
  lend.Take(0);
  lend.UIAsked();
  EXPECT_EQ(lend.LetGo(kBoard, true, Open), Goes::kToUI);
}

TEST(OverlayLend, ATabClosedUnderTheOverlayGivesItBack) {
  OverlayLend lend;
  lend.Take(kTab);
  EXPECT_EQ(lend.LetGo(kBoard, true, [](uint64_t) { return false; }), Goes::kBack);
}

TEST(OverlayLend, NoPageShownGivesItBack) {
  OverlayLend lend;
  lend.Take(kTab);
  EXPECT_EQ(lend.LetGo(kBoard, false, Open), Goes::kBack);
}

}
}
