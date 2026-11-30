#include "browser_core/popup_hold.h"

#include "base/test/mock_callback.h"
#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core {
namespace {

PopupOpen PagesPopup() {
  return {.page_made = true, .in_front = true, .agent = false, .judged = true, .filtering = true};
}

TEST(PopupHoldTest, HoldsAPagesPopupTheFiltersJudge) {
  EXPECT_TRUE(HoldsPopup(PagesPopup()));
}

TEST(PopupHoldTest, NeverHoldsATabTheUserOpened) {
  PopupOpen open = PagesPopup();
  open.page_made = false;
  EXPECT_FALSE(HoldsPopup(open));
}

TEST(PopupHoldTest, NeverHoldsATabAModifiedClickPutsBehindOrInAWindow) {
  PopupOpen open = PagesPopup();
  open.in_front = false;
  EXPECT_FALSE(HoldsPopup(open));
}

TEST(PopupHoldTest, NeverHoldsATabWhoseFirstAddressTheFiltersDontJudge) {
  PopupOpen open = PagesPopup();
  open.judged = false;
  EXPECT_FALSE(HoldsPopup(open));
}

TEST(PopupHoldTest, NeverHoldsWhileTheNativeBlockerDoesntFilter) {
  PopupOpen open = PagesPopup();
  open.filtering = false;
  EXPECT_FALSE(HoldsPopup(open));
}

TEST(PopupHoldTest, NeverHoldsAnAgentsPagesPopup) {
  PopupOpen open = PagesPopup();
  open.agent = true;
  EXPECT_FALSE(HoldsPopup(open));
}

TEST(PopupHoldTest, ATabNotHeldIsReportedAtOnceWhateverTheFiltersSay) {
  PopupHold before;
  base::MockOnceClosure report;
  EXPECT_CALL(report, Run).Times(0);
  EXPECT_FALSE(before.Report(report.Get()));

  PopupHold closed;
  closed.Asking();
  closed.Decided(true);
  EXPECT_FALSE(closed.Report(report.Get()));
}

TEST(PopupHoldTest, APopupTheFiltersLetThroughIsReportedAtTheirAnswer) {
  PopupHold hold;
  hold.Hold();
  hold.Asking();
  base::MockOnceClosure report;
  EXPECT_CALL(report, Run).Times(0);
  EXPECT_TRUE(hold.Report(report.Get()));
  ::testing::Mock::VerifyAndClearExpectations(&report);
  EXPECT_CALL(report, Run);
  hold.Decided(false);
  EXPECT_FALSE(hold.holding());
}

TEST(PopupHoldTest, APopupTheFiltersCloseIsNeverReported) {
  PopupHold hold;
  hold.Hold();
  hold.Asking();
  base::MockOnceClosure report;
  EXPECT_CALL(report, Run).Times(0);
  EXPECT_TRUE(hold.Report(report.Get()));
  hold.Decided(true);
  hold.Ended();
}

TEST(PopupHoldTest, AnAnswerBeforeTheTabStripHasTheTabStands) {
  PopupHold through;
  through.Asking();
  through.Decided(false);
  through.Hold();
  base::MockOnceClosure report;
  EXPECT_CALL(report, Run).Times(0);
  EXPECT_FALSE(through.Report(report.Get()));

  PopupHold closed;
  closed.Asking();
  closed.Decided(true);
  closed.Hold();
  EXPECT_TRUE(closed.Report(report.Get()));
}

TEST(PopupHoldTest, APopupThatNeverMakesARequestIsReported) {
  PopupHold hold;
  hold.Hold();
  base::MockOnceClosure report;
  EXPECT_TRUE(hold.Report(report.Get()));
  EXPECT_CALL(report, Run);
  hold.Ended();
  EXPECT_FALSE(hold.holding());
}

TEST(PopupHoldTest, APopupWhoseOpenerGoesBeforeTheFiltersAreAskedIsReported) {
  PopupHold hold;
  hold.Hold();
  base::MockOnceClosure report;
  EXPECT_TRUE(hold.Report(report.Get()));
  EXPECT_CALL(report, Run);
  hold.OpenerGone();
  EXPECT_FALSE(hold.holding());
}

TEST(PopupHoldTest, APopupWhoseOpenerGoesWhileTheFiltersAreAskedGetsTheirAnswer) {
  PopupHold through;
  through.Hold();
  through.Asking();
  base::MockOnceClosure listed;
  EXPECT_TRUE(through.Report(listed.Get()));
  EXPECT_CALL(listed, Run).Times(0);
  through.OpenerGone();
  EXPECT_TRUE(through.holding());
  ::testing::Mock::VerifyAndClearExpectations(&listed);
  EXPECT_CALL(listed, Run);
  through.Decided(false);

  PopupHold closed;
  closed.Hold();
  closed.Asking();
  base::MockOnceClosure dropped;
  EXPECT_CALL(dropped, Run).Times(0);
  EXPECT_TRUE(closed.Report(dropped.Get()));
  closed.OpenerGone();
  closed.Decided(true);
  EXPECT_FALSE(closed.holding());
}

}
}
