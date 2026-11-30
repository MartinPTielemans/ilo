#include "browser_core/agent_space_rule.h"

#include <memory>
#include <vector>

#include "base/functional/bind.h"
#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core::agent_space_rule {
namespace {

constexpr Ask kAsks[] = {Ask::kPaste,       Ask::kCopy,
                         Ask::kFilePicker,  Ask::kDevice,
                         Ask::kLinkPreview, Ask::kPictureInPicture,
                         Ask::kAutoplay};

TEST(AgentSpaceRuleTest, ATabOfTheUsersIsRefusedNothing) {
  for (Ask ask : kAsks) {
    EXPECT_FALSE(Refuses(ask, {.agents = false, .held = false}));
    EXPECT_FALSE(Refuses(ask, {.agents = false, .held = true}));
  }
}

TEST(AgentSpaceRuleTest, APageInAnAgentsSpaceIsRefusedEachOfThem) {
  for (Ask ask : kAsks) {
    EXPECT_TRUE(Refuses(ask, {.agents = true, .held = false}));
  }
}

TEST(AgentSpaceRuleTest, AHeldTabTakesTheUsersPaste) {
  EXPECT_FALSE(Refuses(Ask::kPaste, {.agents = true, .held = true}));
}

TEST(AgentSpaceRuleTest, AHeldTabTakesTheUsersCopy) {
  EXPECT_FALSE(Refuses(Ask::kCopy, {.agents = true, .held = true}));
}

TEST(AgentSpaceRuleTest, AThreadsTabIsRefusedAutoplayWhereTheUsersIsNot) {
  EXPECT_TRUE(Refuses(Ask::kAutoplay, {.agents = true, .held = false}));
  EXPECT_FALSE(Refuses(Ask::kAutoplay, {.agents = false, .held = false}));
}

TEST(AgentSpaceRuleTest, AHeldTabAutoplaysAsTheUsersDoes) {
  EXPECT_FALSE(Refuses(Ask::kAutoplay, {.agents = true, .held = true}));
}

TEST(AgentSpaceRuleTest, AHeldTabStillGetsNoFilePicker) {
  EXPECT_TRUE(Refuses(Ask::kFilePicker, {.agents = true, .held = true}));
}

TEST(AgentSpaceRuleTest, AHeldTabStillGetsNoDevice) {
  EXPECT_TRUE(Refuses(Ask::kDevice, {.agents = true, .held = true}));
}

TEST(AgentSpaceRuleTest, AHeldTabStillGetsNoPictureInPicture) {
  EXPECT_TRUE(Refuses(Ask::kPictureInPicture, {.agents = true, .held = true}));
}

TEST(AgentSpaceRuleTest, AHeldTabOpensTheUsersLinkPreview) {
  EXPECT_FALSE(Refuses(Ask::kLinkPreview, {.agents = true, .held = true}));
}

TEST(AgentSpaceRuleTest, ThePageMenuHasNoLinkPreviewRowInAnAgentsSpace) {
  EXPECT_FALSE(MenuHasLinkPreviewRow(true, {.agents = true, .held = false}));
}

TEST(AgentSpaceRuleTest, ThePageMenuHasTheLinkPreviewRowForAWebLinkWhereTheClickOpensOne) {
  EXPECT_TRUE(MenuHasLinkPreviewRow(true, {.agents = false, .held = false}));
  EXPECT_TRUE(MenuHasLinkPreviewRow(true, {.agents = true, .held = true}));
  EXPECT_FALSE(MenuHasLinkPreviewRow(false, {.agents = false, .held = false}));
}

TEST(AgentSpaceRuleTest, ATabMadeForASpaceIsListedThere) {
  EXPECT_EQ(Listed::kInTheSpaceItWasMadeFor, ListedIn({.made_for_a_space = true,
                                                       .its_space_is_there = true,
                                                       .opener_in_users_space = true,
                                                       .window_shows_users_space = true,
                                                       .profile_has_users_space = true}));
}

TEST(AgentSpaceRuleTest, ATabWhoseSpaceIsGoneIsClosed) {
  EXPECT_EQ(Listed::kClosed, ListedIn({.made_for_a_space = true,
                                       .its_space_is_there = false,
                                       .opener_in_users_space = true,
                                       .window_shows_users_space = true,
                                       .profile_has_users_space = true}));
}

TEST(AgentSpaceRuleTest, ATabAUsersPageOpenedIsListedInItsOpenersSpace) {
  EXPECT_EQ(Listed::kInItsOpenersSpace, ListedIn({.opener_in_users_space = true,
                                                  .window_shows_users_space = false,
                                                  .profile_has_users_space = true}));
}

TEST(AgentSpaceRuleTest, ATabWithNoOpenerOfTheUsersIsListedInTheUsersSpaceTheWindowShows) {
  EXPECT_EQ(Listed::kInTheSpaceShown,
            ListedIn({.window_shows_users_space = true, .profile_has_users_space = true}));
}

TEST(AgentSpaceRuleTest, ATabOpenedWhileTheWindowShowsAnAgentsSpaceIsListedInTheUsersFirst) {
  EXPECT_EQ(Listed::kInTheUsersFirstSpace, ListedIn({.profile_has_users_space = true}));
}

TEST(AgentSpaceRuleTest, ATabWithNoSpaceOfTheUsersToGoToIsClosed) {
  EXPECT_EQ(Listed::kClosed, ListedIn({}));
}

TEST(AgentSpaceRuleTest, ATabWithNowhereElseGoesToASpaceOfTheUsersInItsProfile) {
  EXPECT_TRUE(TakesATabWithNowhereElse({.of_the_tabs_profile = true}));
}

TEST(AgentSpaceRuleTest, ATabWithNowhereElseNeverGoesToAnAgentsSpace) {
  EXPECT_FALSE(TakesATabWithNowhereElse({.agents = true, .of_the_tabs_profile = true}));
}

TEST(AgentSpaceRuleTest, ATabWithNowhereElseNeverGoesToAWindowsOwnSpace) {
  EXPECT_FALSE(TakesATabWithNowhereElse({.a_windows_own = true, .of_the_tabs_profile = true}));
}

TEST(AgentSpaceRuleTest, ATabWithNowhereElseNeverGoesToAnotherProfilesSpace) {
  EXPECT_FALSE(TakesATabWithNowhereElse({}));
}

TEST(AgentSpaceRuleTest, AnAgentsTabGoesToItsSpaceInTheProfileAsked) {
  const std::vector<AgentSpace> spaces = {
      {.agent = "app", .profile = "Default"},
      {.agent = "other", .profile = "Profile 2"},
      {.agent = "app", .profile = "Profile 2"},
  };
  EXPECT_EQ(AgentSpaceIn(spaces, "app", "Default"), 0);
  EXPECT_EQ(AgentSpaceIn(spaces, "app", "Profile 2"), 2);
  EXPECT_EQ(AgentSpaceIn(spaces, "other", "Default"), -1);
  EXPECT_EQ(AgentSpaceIn(spaces, "app", "Profile 3"), -1);
  EXPECT_EQ(AgentSpaceIn(spaces, "", "Default"), -1);
}

TEST(AgentSpaceRuleTest, TheFirstSpaceInAProfileIsTheAgents) {
  const std::vector<AgentSpace> spaces = {
      {.agent = "app", .profile = "Default"},
      {.agent = "app", .profile = "Default"},
  };
  EXPECT_EQ(AgentSpaceIn(spaces, "app", "Default"), 0);
}

TEST(AgentSpaceRuleTest, NoProfileFindsTheLastMade) {
  const std::vector<AgentSpace> spaces = {
      {.agent = "task-1", .profile = "Profile 2"},
      {.agent = "app", .profile = "Default"},
  };
  EXPECT_EQ(AgentSpaceIn(spaces, "task-1", ""), 0);
  EXPECT_EQ(AgentSpaceIn(spaces, "app", ""), 1);
  EXPECT_EQ(AgentSpaceIn({}, "app", ""), -1);
}

TEST(AgentSpaceRuleTest, ATabOpensOnlyInItsSpacesOwnProfile) {
  EXPECT_TRUE(OpensIn("Profile 2", "Profile 2"));
  EXPECT_FALSE(OpensIn("Profile 2", "Default"));
  EXPECT_FALSE(OpensIn("", ""));
}

TEST(AgentSpaceRuleTest, ThePickIsTheProfileThatVisitedTheSiteLast) {
  EXPECT_EQ(Picked({{.profile = 1, .order = 0, .loaded = true, .last_visit = 100},
                    {.profile = 2, .order = 1, .loaded = true, .last_visit = 300},
                    {.profile = 3, .order = 2, .loaded = true, .last_visit = 200}}),
            2u);
}

TEST(AgentSpaceRuleTest, ATieGoesToTheProfileGivenFirst) {
  EXPECT_EQ(Picked({{.profile = 3, .order = 1, .loaded = true, .last_visit = 100},
                    {.profile = 2, .order = 0, .loaded = true, .last_visit = 100}}),
            2u);
}

TEST(AgentSpaceRuleTest, NoVisitIsNoPick) {
  EXPECT_EQ(Picked({}), 0u);
  EXPECT_EQ(Picked({{.profile = 1, .loaded = true, .last_visit = 0}}), 0u);
}

TEST(AgentSpaceRuleTest, APrivateOrUnloadedProfileIsNeverPicked) {
  EXPECT_EQ(Picked({{.profile = 1, .order = 0, .loaded = true, .last_visit = 100},
                    {.profile = 2, .order = 1, .loaded = true, .private_session = true,
                     .last_visit = 900},
                    {.profile = 3, .order = 2, .loaded = false, .last_visit = 800}}),
            1u);
  EXPECT_EQ(Picked({{.profile = 2, .loaded = true, .private_session = true, .last_visit = 9}}),
            0u);
}

TEST(AgentSpaceRuleTest, APickReadsThePagesHostItsSiteAndTheSitesWwwHostOnce) {
  EXPECT_EQ(PickHosts("mail.example.com", "example.com"),
            (std::vector<std::string>{"mail.example.com", "example.com", "www.example.com"}));
  EXPECT_EQ(PickHosts("www.example.com", "example.com"),
            (std::vector<std::string>{"www.example.com", "example.com"}));
  EXPECT_EQ(PickHosts("localhost", "localhost"),
            (std::vector<std::string>{"localhost", "www.localhost"}));
  EXPECT_TRUE(PickHosts("", "").empty());
}

TEST(AgentSpaceRuleTest, AnAgentWithNoSpaceInAProfileGetsOneInTheSessionAsked) {
  EXPECT_EQ(MakingIn(Session::kNone, Session::kProfiles), Making::kMakes);
  EXPECT_EQ(MakingIn(Session::kNone, Session::kPrivate), Making::kMakes);
}

TEST(AgentSpaceRuleTest, AnAgentGetsTheSpaceItHasInTheSessionAsked) {
  EXPECT_EQ(MakingIn(Session::kProfiles, Session::kProfiles), Making::kGivesItsOwn);
  EXPECT_EQ(MakingIn(Session::kPrivate, Session::kPrivate), Making::kGivesItsOwn);
}

TEST(AgentSpaceRuleTest, NoCallGivesAnAgentsSpaceOfTheProfilesOtherSession) {
  EXPECT_EQ(MakingIn(Session::kProfiles, Session::kPrivate), Making::kRefuses);
  EXPECT_EQ(MakingIn(Session::kPrivate, Session::kProfiles), Making::kRefuses);
}

TEST(AgentSpaceRuleTest, AnAgentsSpaceOfTheProfileIsHeldByAWindowOfTheUsersSpaces) {
  EXPECT_EQ(HostIn({{.private_window = true, .own = true, .of_the_profile = true},
                    {.of_the_profile = true},
                    {}},
                   Session::kProfiles),
            1);
  EXPECT_EQ(
      HostIn({{}, {.shows_the_space = true}, {}, {.shows_the_space = true}}, Session::kProfiles),
      3);
  EXPECT_EQ(HostIn({{.own = true}, {.private_window = true, .own = true}}, Session::kProfiles), -1);
}

TEST(AgentSpaceRuleTest, AnAgentsPrivateSpaceIsHeldByAPrivateWindowOfItsProfile) {
  EXPECT_EQ(HostIn({{.of_the_profile = true, .shows_the_space = true},
                    {.own = true, .of_the_profile = true},
                    {.private_window = true, .own = true},
                    {.private_window = true, .own = true, .closing = true, .of_the_profile = true},
                    {.private_window = true, .own = true, .of_the_profile = true},
                    {.private_window = true, .own = true, .of_the_profile = true}},
                   Session::kPrivate),
            4);
}

TEST(AgentSpaceRuleTest, AnAgentsPrivateSpaceIsHeldByNoOtherWindow) {
  EXPECT_EQ(HostIn({{.of_the_profile = true, .shows_the_space = true},
                    {.own = true, .of_the_profile = true},
                    {.private_window = true, .own = true},
                    {.private_window = true, .own = true, .closing = true, .of_the_profile = true}},
                   Session::kPrivate),
            -1);
  EXPECT_EQ(HostIn({}, Session::kPrivate), -1);
  EXPECT_EQ(HostIn({{.private_window = true, .own = true, .of_the_profile = true}}, Session::kNone),
            -1);
}

TEST(AgentSpaceRuleTest, AnAgentsPrivatePageMovesToAPrivateWindowOfItsProfile) {
  EXPECT_TRUE(
      MovesOutOfPrivate({.to_private_window = true, .same_profile = true, .session_runs = true}));
}

TEST(AgentSpaceRuleTest, AnAgentsPrivatePageNeverMovesToTheProfilesOwnSpaces) {
  EXPECT_FALSE(MovesOutOfPrivate({.same_profile = true, .session_runs = true}));
}

TEST(AgentSpaceRuleTest, AnAgentsPrivatePageNeverMovesToAnotherProfile) {
  EXPECT_FALSE(MovesOutOfPrivate({.to_private_window = true, .session_runs = true}));
  EXPECT_FALSE(MovesOutOfPrivate({.session_runs = true}));
}

TEST(AgentSpaceRuleTest, AnAgentsPrivatePageNeverMovesToAnAgentsSpace) {
  EXPECT_FALSE(MovesOutOfPrivate({.to_agents = true, .same_profile = true, .session_runs = true}));
  EXPECT_FALSE(MovesOutOfPrivate(
      {.to_agents = true, .to_private_window = true, .same_profile = true, .session_runs = true}));
}

TEST(AgentSpaceRuleTest, AnAgentsPrivatePageNeverMovesOnceItsSessionHasEnded) {
  EXPECT_FALSE(MovesOutOfPrivate({.to_private_window = true, .same_profile = true}));
}

TEST(AgentSpaceRuleTest, AnAgentHasATabOnlyInItsOwnSpace) {
  EXPECT_TRUE(AgentHas("app", "app"));
  EXPECT_FALSE(AgentHas("app", "other"));
  EXPECT_FALSE(AgentHas("", ""));
}

TEST(AgentSpaceRuleTest, AnAgentHasNoPageTheUserKeptFromItsPrivateSpace) {
  ASSERT_TRUE(
      MovesOutOfPrivate({.to_private_window = true, .same_profile = true, .session_runs = true}));
  EXPECT_FALSE(AgentHas("app", ""));
}

TEST(AgentSpaceRuleTest, APrivateWindowsTabMovesIntoAnAgentsSpaceOfItsSession) {
  EXPECT_TRUE(MovesIntoPrivate({.from_private_window = true,
                                .to_private_agents = true,
                                .same_profile = true,
                                .session_runs = true}));
}

TEST(AgentSpaceRuleTest, NoTabOfTheProfilesOwnMovesIntoAnAgentsPrivateSpace) {
  EXPECT_FALSE(
      MovesIntoPrivate({.to_private_agents = true, .same_profile = true, .session_runs = true}));
}

TEST(AgentSpaceRuleTest, NoTabOfAnotherPrivateSessionMovesIntoAnAgentsPrivateSpace) {
  EXPECT_FALSE(MovesIntoPrivate(
      {.from_private_window = true, .to_private_agents = true, .session_runs = true}));
}

TEST(AgentSpaceRuleTest, NoTabMovesIntoAnAgentsPrivateSpaceOnceItsSessionHasEnded) {
  EXPECT_FALSE(MovesIntoPrivate(
      {.from_private_window = true, .to_private_agents = true, .same_profile = true}));
}

TEST(AgentSpaceRuleTest, APrivateWindowsTabNeverMovesIntoAProfilesOwnSpace) {
  EXPECT_FALSE(
      MovesIntoPrivate({.from_private_window = true, .same_profile = true, .session_runs = true}));
  EXPECT_FALSE(MovesIntoPrivate({.from_private_window = true, .session_runs = true}));
}

TEST(AgentSpaceRuleTest, AProfilesAnswerComesOnceWithTheVisitItRead) {
  std::vector<int64_t> heard;
  {
    PickAnswer answer(base::BindOnce([](std::vector<int64_t>* heard,
                                        int64_t last) { heard->push_back(last); },
                                     &heard));
    answer.Answer(42);
    answer.Answer(7);
  }
  EXPECT_EQ(heard, std::vector<int64_t>{42});
}

TEST(AgentSpaceRuleTest, AReadDroppedUnansweredAnswersNone) {
  std::vector<int64_t> heard;
  auto answer = std::make_unique<PickAnswer>(base::BindOnce(
      [](std::vector<int64_t>* heard, int64_t last) { heard->push_back(last); }, &heard));
  answer.reset();
  EXPECT_EQ(heard, std::vector<int64_t>{0});
}

}
}
