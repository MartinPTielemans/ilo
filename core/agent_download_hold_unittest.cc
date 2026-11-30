#include "browser_core/agent_download_hold.h"

#include "base/files/file_path.h"
#include "base/test/mock_callback.h"
#include "components/download/public/common/mock_download_item.h"
#include "testing/gmock/include/gmock/gmock.h"
#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core {
namespace {

using ::testing::NiceMock;
using ::testing::Return;
using ::testing::ReturnRefOfCopy;

constexpr base::FilePath::CharType kHalfway[] =
    FILE_PATH_LITERAL("/downloads/report.docx.crdownload");

TEST(AgentDownloadHoldTest, HoldsOnlyAnAgentsDownload) {
  NiceMock<download::MockDownloadItem> item;
  base::MockOnceClosure again;
  EXPECT_CALL(again, Run).Times(0);
  EXPECT_FALSE(HoldCompletion(&item, again.Get()));
}

TEST(AgentDownloadHoldTest, AYesCompletesAFileThatCameWhileItAsked) {
  NiceMock<download::MockDownloadItem> item;
  MarkAgentDownload(&item, "claude-code", 20);
  base::MockOnceClosure again;
  EXPECT_CALL(again, Run).Times(0);
  EXPECT_TRUE(HoldCompletion(&item, again.Get()));
  ::testing::Mock::VerifyAndClearExpectations(&again);

  EXPECT_CALL(item, Resume(true));
  EXPECT_CALL(item, GetState()).WillRepeatedly(Return(download::DownloadItem::IN_PROGRESS));
  EXPECT_CALL(again, Run);
  AllowAgentDownload(&item);
  base::MockOnceClosure later;
  EXPECT_CALL(later, Run).Times(0);
  EXPECT_FALSE(HoldCompletion(&item, later.Get()));
}

TEST(AgentDownloadHoldTest, ANoCancelsAFileThatCameWhileItAsked) {
  NiceMock<download::MockDownloadItem> item;
  MarkAgentDownload(&item, "claude-code", 20);
  base::MockOnceClosure again;
  EXPECT_CALL(again, Run).Times(0);
  EXPECT_TRUE(HoldCompletion(&item, again.Get()));
  EXPECT_CALL(item, Resume).Times(0);
  EXPECT_CALL(item, Cancel(true));
  EXPECT_CALL(item, Remove());
  RefuseAgentDownload(&item);
}

TEST(AgentDownloadHoldTest, AsksToPauseOnlyOnceItsTargetIsResolved) {
  NiceMock<download::MockDownloadItem> item;
  MarkAgentDownload(&item, "claude-code", 20);
  EXPECT_CALL(item, Pause()).Times(0);
  ON_CALL(item, GetState()).WillByDefault(Return(download::DownloadItem::IN_PROGRESS));
  ON_CALL(item, GetFullPath()).WillByDefault(ReturnRefOfCopy(base::FilePath()));
  EXPECT_FALSE(ResolvedToPause(&item));
  ON_CALL(item, GetFullPath()).WillByDefault(ReturnRefOfCopy(base::FilePath(kHalfway)));
  EXPECT_TRUE(ResolvedToPause(&item));
  EXPECT_FALSE(ResolvedToPause(&item));
  ::testing::Mock::VerifyAndClearExpectations(&item);

  ON_CALL(item, GetState()).WillByDefault(Return(download::DownloadItem::IN_PROGRESS));
  EXPECT_CALL(item, Pause()).Times(1);
  PauseHeld(&item);
}

TEST(AgentDownloadHoldTest, NeverPausesTheUsersOneAllowedOrOneEnded) {
  NiceMock<download::MockDownloadItem> users;
  ON_CALL(users, GetState()).WillByDefault(Return(download::DownloadItem::IN_PROGRESS));
  ON_CALL(users, GetFullPath()).WillByDefault(ReturnRefOfCopy(base::FilePath(kHalfway)));
  EXPECT_CALL(users, Pause()).Times(0);
  EXPECT_FALSE(ResolvedToPause(&users));
  PauseHeld(&users);

  NiceMock<download::MockDownloadItem> allowed;
  MarkAgentDownload(&allowed, "claude-code", 20);
  ON_CALL(allowed, GetState()).WillByDefault(Return(download::DownloadItem::IN_PROGRESS));
  ON_CALL(allowed, GetFullPath()).WillByDefault(ReturnRefOfCopy(base::FilePath(kHalfway)));
  EXPECT_TRUE(ResolvedToPause(&allowed));
  AllowAgentDownload(&allowed);
  EXPECT_CALL(allowed, Pause()).Times(0);
  PauseHeld(&allowed);

  NiceMock<download::MockDownloadItem> ended;
  MarkAgentDownload(&ended, "claude-code", 20);
  ON_CALL(ended, GetState()).WillByDefault(Return(download::DownloadItem::CANCELLED));
  EXPECT_CALL(ended, Pause()).Times(0);
  PauseHeld(&ended);
}

TEST(AgentDownloadHoldTest, KnowsItsAgentUntilItEnds) {
  NiceMock<download::MockDownloadItem> item;
  std::string agent;
  uint64_t tab = 0;
  EXPECT_FALSE(AgentDownloadOf(&item, &agent, &tab));
  MarkAgentDownload(&item, "claude-code", 20);
  ASSERT_TRUE(AgentDownloadOf(&item, &agent, &tab));
  EXPECT_EQ(agent, "claude-code");
  EXPECT_EQ(tab, 20u);
  ForgetAgentDownload(&item);
  EXPECT_FALSE(AgentDownloadOf(&item, &agent, &tab));
}

}
}
