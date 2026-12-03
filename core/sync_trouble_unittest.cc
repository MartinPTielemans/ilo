#include "browser_core/sync_trouble.h"

#include "components/sync/base/data_type.h"
#include "components/sync/engine/events/get_updates_response_event.h"
#include "components/sync/engine/polling_constants.h"
#include "components/sync/protocol/sync.pb.h"
#include "testing/gtest/include/gtest/gtest.h"

namespace browser_core::sync_trouble {
namespace {

using syncer::SyncerError;

const base::Time kStart = base::Time::FromMillisecondsSinceUnixEpoch(1'700'000'000'000);

bc_sync_activity Shown(const Cycles& cycles) {
  bc_sync_activity activity = {};
  cycles.Read(&activity);
  return activity;
}

bool End(Cycles& cycles, int trouble, base::Time at, const Refused& refused = Refused()) {
  return cycles.Ended(trouble, refused, at, at);
}

Refused Of(int kind, int count) {
  Refused refused;
  for (int i = 0; i < count; ++i) {
    refused.Add(kind);
  }
  return refused;
}

base::DictValue Downloaded(syncer::DataTypeSet types) {
  sync_pb::ClientToServerResponse response;
  for (syncer::DataType type : types) {
    response.mutable_get_updates()->add_new_progress_marker()->set_data_type_id(
        syncer::GetSpecificsFieldNumberFromDataType(type));
  }
  return syncer::GetUpdatesResponseEvent(base::Time(), response, SyncerError::Success())
      .ToValue(false);
}

TEST(SyncTroubleTest, ADownloadSaysWhetherItAnsweredSpacesAndDevices) {
  EXPECT_EQ(Answered(Downloaded({syncer::ILO_SPACE, syncer::DEVICE_INFO, syncer::BOOKMARKS})),
            syncer::DataTypeSet({syncer::ILO_SPACE, syncer::DEVICE_INFO}));
  EXPECT_EQ(Answered(Downloaded({syncer::BOOKMARKS})), syncer::DataTypeSet());
  EXPECT_EQ(Answered(Downloaded({})), syncer::DataTypeSet());
  EXPECT_EQ(Answered(base::DictValue()), syncer::DataTypeSet());
}

TEST(SyncTroubleTest, EachErrorIsItsKind) {
  const SyncerError ok = SyncerError::Success();
  const Refused none;
  EXPECT_EQ(Classify(ok, ok, none), BC_SYNC_TROUBLE_NONE);
  EXPECT_EQ(Classify(SyncerError::NetworkError(-106), ok, none), BC_SYNC_TROUBLE_OFFLINE);
  EXPECT_EQ(Classify(SyncerError::HttpError(net::HTTP_INTERNAL_SERVER_ERROR), ok, none),
            BC_SYNC_TROUBLE_SERVER);
  EXPECT_EQ(Classify(SyncerError::HttpError(net::HTTP_BAD_GATEWAY), ok, none),
            BC_SYNC_TROUBLE_SERVER);
  EXPECT_EQ(Classify(SyncerError::HttpError(net::HTTP_UNAUTHORIZED), ok, none),
            BC_SYNC_TROUBLE_SIGN_IN);
  EXPECT_EQ(Classify(SyncerError::ProtocolViolationError(), ok, none), BC_SYNC_TROUBLE_SERVER);
  EXPECT_EQ(Classify(SyncerError::ProtocolError(syncer::THROTTLED), ok, none),
            BC_SYNC_TROUBLE_THROTTLED);
  EXPECT_EQ(Classify(SyncerError::ProtocolError(syncer::NOT_MY_BIRTHDAY), ok, none),
            BC_SYNC_TROUBLE_SERVER);
  EXPECT_EQ(Classify(ok, SyncerError::NetworkError(-106), none), BC_SYNC_TROUBLE_OFFLINE);
  EXPECT_EQ(Classify(ok, SyncerError::ProtocolError(syncer::CONFLICT), none),
            BC_SYNC_TROUBLE_NONE);
  EXPECT_EQ(Classify(ok, SyncerError::ProtocolError(syncer::TRANSIENT_ERROR), none),
            BC_SYNC_TROUBLE_SERVER);
  const Refused three = Of(BC_SYNC_KIND_SPACES, 3);
  EXPECT_EQ(Classify(ok, SyncerError::ProtocolError(syncer::TRANSIENT_ERROR), three),
            BC_SYNC_TROUBLE_REFUSED);
  EXPECT_EQ(Classify(ok, SyncerError::ProtocolError(syncer::INVALID_MESSAGE), three),
            BC_SYNC_TROUBLE_REFUSED);
  EXPECT_EQ(Classify(SyncerError::NetworkError(-106),
                     SyncerError::ProtocolError(syncer::TRANSIENT_ERROR), three),
            BC_SYNC_TROUBLE_OFFLINE);
}

TEST(SyncTroubleTest, KindsAreSettingsNames) {
  EXPECT_EQ(KindOfField("ilo_space"), BC_SYNC_KIND_SPACES);
  EXPECT_EQ(KindOfField("bookmark"), BC_SYNC_KIND_BOOKMARKS);
  EXPECT_EQ(KindOfField("password"), BC_SYNC_KIND_PASSWORDS);
  EXPECT_EQ(KindOfField("session"), BC_SYNC_KIND_OPEN_TABS);
  EXPECT_EQ(KindOfField("ilo_setting"), BC_SYNC_KIND_SETTINGS);
  EXPECT_EQ(KindOfField("preference"), BC_SYNC_KIND_SETTINGS);
  EXPECT_EQ(KindOfField("extension"), BC_SYNC_KIND_EXTENSIONS);
  EXPECT_EQ(KindOfField("device_info"), BC_SYNC_KIND_OTHER);
  EXPECT_EQ(Of(BC_SYNC_KIND_BOOKMARKS, 2).kind(), BC_SYNC_KIND_BOOKMARKS);
  Refused mixed = Of(BC_SYNC_KIND_BOOKMARKS, 2);
  mixed.Add(BC_SYNC_KIND_PASSWORDS);
  EXPECT_EQ(mixed.count(), 3);
  EXPECT_EQ(mixed.kind(), BC_SYNC_KIND_OTHER);
}

TEST(SyncTroubleTest, AMissedCycleShowsNothing) {
  Cycles cycles;
  EXPECT_FALSE(End(cycles, BC_SYNC_TROUBLE_OFFLINE, kStart));
  EXPECT_FALSE(End(cycles, BC_SYNC_TROUBLE_OFFLINE, kStart + base::Seconds(30)));
  EXPECT_EQ(Shown(cycles).trouble, BC_SYNC_TROUBLE_NONE);
  EXPECT_FALSE(End(cycles, BC_SYNC_TROUBLE_NONE, kStart + base::Seconds(60)));
  EXPECT_FALSE(End(cycles, BC_SYNC_TROUBLE_SERVER, kStart + base::Seconds(90)));
  EXPECT_FALSE(End(cycles, BC_SYNC_TROUBLE_SERVER, kStart + base::Seconds(100)));
  EXPECT_EQ(Shown(cycles).trouble, BC_SYNC_TROUBLE_NONE);
}

TEST(SyncTroubleTest, ThreeInARowShowSinceTheFirst) {
  Cycles cycles;
  End(cycles, BC_SYNC_TROUBLE_OFFLINE, kStart);
  End(cycles, BC_SYNC_TROUBLE_OFFLINE, kStart + base::Seconds(10));
  EXPECT_TRUE(End(cycles, BC_SYNC_TROUBLE_SERVER, kStart + base::Seconds(20)));
  bc_sync_activity shown = Shown(cycles);
  EXPECT_EQ(shown.trouble, BC_SYNC_TROUBLE_SERVER);
  EXPECT_EQ(shown.since, kStart.InMillisecondsFSinceUnixEpoch());
  EXPECT_EQ(shown.refused, 0);
  EXPECT_FALSE(End(cycles, BC_SYNC_TROUBLE_SERVER, kStart + base::Seconds(40)));
  EXPECT_TRUE(End(cycles, BC_SYNC_TROUBLE_NONE, kStart + base::Seconds(80)));
  shown = Shown(cycles);
  EXPECT_EQ(shown.trouble, BC_SYNC_TROUBLE_NONE);
  EXPECT_EQ(shown.since, 0);
}

TEST(SyncTroubleTest, TwoMinutesOfFailuresShow) {
  Cycles cycles;
  End(cycles, BC_SYNC_TROUBLE_OFFLINE, kStart);
  EXPECT_FALSE(End(cycles, BC_SYNC_TROUBLE_OFFLINE, kStart + base::Seconds(119)));
  Cycles later;
  End(later, BC_SYNC_TROUBLE_OFFLINE, kStart);
  EXPECT_TRUE(End(later, BC_SYNC_TROUBLE_OFFLINE, kStart + base::Minutes(2)));
  EXPECT_EQ(Shown(later).trouble, BC_SYNC_TROUBLE_OFFLINE);
}

TEST(SyncTroubleTest, ASleepBetweenFailuresStartsTheRunAgain) {
  Cycles cycles;
  End(cycles, BC_SYNC_TROUBLE_OFFLINE, kStart);
  const base::Time woke = kStart + base::Hours(8);
  EXPECT_FALSE(End(cycles, BC_SYNC_TROUBLE_OFFLINE, woke));
  EXPECT_EQ(Shown(cycles).trouble, BC_SYNC_TROUBLE_NONE);
  EXPECT_FALSE(End(cycles, BC_SYNC_TROUBLE_OFFLINE, woke + base::Seconds(1)));
  EXPECT_TRUE(End(cycles, BC_SYNC_TROUBLE_OFFLINE, woke + base::Seconds(3)));
  const bc_sync_activity shown = Shown(cycles);
  EXPECT_EQ(shown.trouble, BC_SYNC_TROUBLE_OFFLINE);
  EXPECT_EQ(shown.since, woke.InMillisecondsFSinceUnixEpoch());
}

TEST(SyncTroubleTest, TheLongestRetryWaitKeepsTheRun) {
  Cycles cycles;
  End(cycles, BC_SYNC_TROUBLE_SERVER, kStart);
  const base::Time next = kStart + syncer::kMaxBackoffTime;
  EXPECT_TRUE(cycles.Ended(BC_SYNC_TROUBLE_SERVER, Refused(), next, next + base::Seconds(2)));
  EXPECT_EQ(Shown(cycles).since, kStart.InMillisecondsFSinceUnixEpoch());
}

TEST(SyncTroubleTest, ARefusalSaysHowManyOfWhat) {
  Cycles cycles;
  const Refused two = Of(BC_SYNC_KIND_SPACES, 2);
  End(cycles, BC_SYNC_TROUBLE_REFUSED, kStart, two);
  End(cycles, BC_SYNC_TROUBLE_REFUSED, kStart + base::Seconds(30), two);
  EXPECT_TRUE(
      End(cycles, BC_SYNC_TROUBLE_REFUSED, kStart + base::Seconds(60), Of(BC_SYNC_KIND_SPACES, 3)));
  bc_sync_activity shown = Shown(cycles);
  EXPECT_EQ(shown.trouble, BC_SYNC_TROUBLE_REFUSED);
  EXPECT_EQ(shown.refused, 3);
  EXPECT_EQ(shown.refused_kind, BC_SYNC_KIND_SPACES);
  EXPECT_TRUE(End(cycles, BC_SYNC_TROUBLE_OFFLINE, kStart + base::Seconds(90)));
  shown = Shown(cycles);
  EXPECT_EQ(shown.trouble, BC_SYNC_TROUBLE_OFFLINE);
  EXPECT_EQ(shown.refused, 0);
  EXPECT_EQ(shown.since, kStart.InMillisecondsFSinceUnixEpoch());
}

TEST(SyncTroubleTest, ThrottledShowsAtOnce) {
  Cycles cycles;
  End(cycles, BC_SYNC_TROUBLE_OFFLINE, kStart);
  End(cycles, BC_SYNC_TROUBLE_OFFLINE, kStart + base::Seconds(10));
  EXPECT_TRUE(End(cycles, BC_SYNC_TROUBLE_THROTTLED, kStart + base::Seconds(20)));
  EXPECT_EQ(Shown(cycles).trouble, BC_SYNC_TROUBLE_THROTTLED);
  EXPECT_EQ(Shown(cycles).since, 0);
  EXPECT_FALSE(End(cycles, BC_SYNC_TROUBLE_OFFLINE, kStart + base::Seconds(30)));
  EXPECT_EQ(Shown(cycles).trouble, BC_SYNC_TROUBLE_THROTTLED);
  EXPECT_TRUE(End(cycles, BC_SYNC_TROUBLE_NONE, kStart + base::Seconds(40)));
  EXPECT_EQ(Shown(cycles).trouble, BC_SYNC_TROUBLE_NONE);
}

TEST(SyncTroubleTest, ResetForgetsTheRun) {
  Cycles cycles;
  for (int i = 0; i < 3; ++i) {
    End(cycles, BC_SYNC_TROUBLE_SIGN_IN, kStart + base::Seconds(i));
  }
  EXPECT_EQ(Shown(cycles).trouble, BC_SYNC_TROUBLE_SIGN_IN);
  cycles.Reset();
  EXPECT_EQ(Shown(cycles).trouble, BC_SYNC_TROUBLE_NONE);
  EXPECT_FALSE(End(cycles, BC_SYNC_TROUBLE_SIGN_IN, kStart + base::Seconds(9)));
}

TEST(SyncTroubleTest, AFailedRefreshIsAnErrorTheLineShows) {
  EXPECT_EQ(FailedRefresh(0), BC_SYNC_TROUBLE_OFFLINE);
  EXPECT_EQ(FailedRefresh(401), BC_SYNC_TROUBLE_SERVER);
  EXPECT_EQ(FailedRefresh(403), BC_SYNC_TROUBLE_SERVER);
  EXPECT_EQ(FailedRefresh(500), BC_SYNC_TROUBLE_SERVER);
  Cycles cycles;
  for (int i = 0; i < 3; ++i) {
    End(cycles, FailedRefresh(401), kStart + base::Seconds(i * 4));
  }
  EXPECT_EQ(Shown(cycles).trouble, BC_SYNC_TROUBLE_SERVER);
  EXPECT_EQ(Shown(cycles).since, kStart.InMillisecondsFSinceUnixEpoch());
}

}
}
