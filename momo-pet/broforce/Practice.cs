// Momo's training room in the game: he goes through the missions one after another, again and again, and
// your campaign is left alone: while he trains the game saves nothing at all, and afterwards it reads your
// progress from the disk again.
using System;
using System.Collections.Generic;
using System.IO;
using System.Runtime.CompilerServices;
using UnityEngine;

namespace Momo
{
    public static class Practice
    {
        class Score { public int runs, best, deaths, won, saved; public float quickest; }

        public static bool On, Needs;
        static readonly byte[] was = new byte[12];
        static readonly List<string> missions = new List<string>();
        static readonly Dictionary<string, Score> scores = new Dictionary<string, Score>();
        static int mission, level, tries;
        static float next, began;
        static string now = "";
        static bool counted, asked;
        static string F(string n) { return Path.Combine(Seat.Dir, n); }

        [MethodImpl(MethodImplOptions.NoInlining)]
        static void KeepsNothing() { }

        static unsafe byte* Save()
        {
            var m = typeof(FileIO).GetMethod("SaveProgress", (System.Reflection.BindingFlags)62, null, Type.EmptyTypes, null).MethodHandle;
            RuntimeHelpers.PrepareMethod(m);
            return (byte*)m.GetFunctionPointer();
        }

        public static unsafe void Begin()
        {
            if (On) return;
            byte* p = Save();
            var to = typeof(Practice).GetMethod("KeepsNothing", (System.Reflection.BindingFlags)62).MethodHandle;
            RuntimeHelpers.PrepareMethod(to);
            // (kept with the game, so that they are never lost)
            var kept = AppDomain.CurrentDomain.GetData("momo save") as byte[];
            if (kept == null) { kept = new byte[12]; for (int i = 0; i < 12; i++) kept[i] = p[i]; AppDomain.CurrentDomain.SetData("momo save", kept); }
            for (int i = 0; i < 12; i++) was[i] = kept[i];
            p[0] = 0x48; p[1] = 0xB8; *(long*)(p + 2) = to.GetFunctionPointer().ToInt64(); p[10] = 0xFF; p[11] = 0xE0;
            On = true; Needs = false; next = 0; now = ""; asked = false;
            missions.Clear(); scores.Clear();
            try { missions.AddRange(File.ReadAllLines(F("missions.txt"))); } catch (Exception) { }
            try
            {
                foreach (var l in File.ReadAllLines(F("scores.txt")))
                {
                    var v = l.Split('\t');
                    if (v.Length == 7) scores[v[0]] = new Score { runs = int.Parse(v[1]), best = int.Parse(v[2]), deaths = int.Parse(v[3]), won = int.Parse(v[4]), saved = int.Parse(v[5]), quickest = float.Parse(v[6], System.Globalization.CultureInfo.InvariantCulture) };
                }
            }
            catch (Exception) { }
            Choose();
            Seat.Log("training: nothing is saved");
        }

        /// Back to your game: the title screen, with your progress as it is on the disk.
        public static unsafe void End()
        {
            if (!On) return;
            On = false;
            try
            {
                typeof(PlayerProgress).GetField("instance", (System.Reflection.BindingFlags)62).SetValue(null, null);
                PlayerProgress.currentWorldMapSaveSlot = -1;
                GameState.Instance.currentWorldmapSave = null;
                LevelSelectionController.ResetLevelAndGameModeToDefault();
                GameState.Instance.ResetToDefault();
                UnityEngine.SceneManagement.SceneManager.LoadScene(LevelSelectionController.MainMenuScene);
                // (saving works again only once your own progress is read back)
                if (PlayerProgress.Instance == null) { Seat.Log("oops no progress read, the game goes on saving nothing"); return; }
            }
            catch (Exception e) { Seat.Log("oops " + e.Message + ", the game goes on saving nothing"); return; }
            byte* p = Save();
            for (int i = 0; i < 12; i++) p[i] = was[i];
            Seat.Log("training over");
        }

        /// The next one to train: the first level not won twice yet, in the order of the world map.
        static void Choose()
        {
            if (missions.Count == 0) return;
            for (int i = 0; i < missions.Count; i++)
            {
                mission = (mission + (now == "" ? 0 : 1)) % missions.Count;
                now = "-";
                level = 0;
                Score s;
                int end;
                if (!ends.TryGetValue(missions[mission], out end)) end = 12;
                while (level < end && scores.TryGetValue(missions[mission] + ":" + level, out s) && s.won >= 2) level++;
                if (level < end && !(scores.TryGetValue(missions[mission] + ":" + level, out s) && s.runs > 0 && s.best == 0)) return;
            }
            level = 0; // (all of them won: from the beginning)
        }

        // how many levels a mission has, once it was seen (past the last one the game shows an empty map)
        static readonly Dictionary<string, int> ends = new Dictionary<string, int>();

        static void Load(string scene, bool map)
        {
            LevelSelectionController.ResetLevelAndGameModeToDefault();
            var g = GameState.Instance;
            g.ResetToDefault();
            g.gameMode = GameMode.Campaign;
            g.loadMode = MapLoadMode.Campaign;
            g.returnToWorldMap = map;
            g.startNewWorldMapGame = false;
            if (!map) { g.campaignName = missions[mission]; g.levelNumber = level; LevelSelectionController.CurrentLevelNum = level; LevelSelectionController.shownHelicopterIntro = true; }
            g.sceneToLoad = scene;
            g.Apply();
            GameModeController.LoadNextScene(g);
        }

        static void Note(bool won, Brain b)
        {
            string key = missions[mission] + ":" + level;
            Score s;
            if (!scores.TryGetValue(key, out s)) scores[key] = s = new Score();
            s.runs++;
            if (b != null) { s.best = Mathf.Max(s.best, won ? 100 : b.Far); s.deaths += won ? 0 : 1; s.saved += b.saved; b.saved = 0; b.Far = 0; b.Afresh(); }
            float took = Time.realtimeSinceStartup - began;
            if (won) { s.won++; if (s.quickest <= 0 || took < s.quickest) s.quickest = took; }
            Seat.Log("training " + key + ": " + (won ? "won in " + (int)took + " s" : "lost") + ", best " + s.best + "%, " + s.runs + " runs");
            var l = new List<string>();
            foreach (var e in scores) l.Add(e.Key + "\t" + e.Value.runs + "\t" + e.Value.best + "\t" + e.Value.deaths + "\t" + e.Value.won + "\t" + e.Value.saved + "\t" + e.Value.quickest.ToString("0.0", System.Globalization.CultureInfo.InvariantCulture));
            try { File.WriteAllLines(F("scores.txt"), l.ToArray()); } catch (Exception) { }
        }

        /// Once a picture, while he trains.
        public static void Step(Brain b, bool joined)
        {
            float t = Time.realtimeSinceStartup;
            if (t < next) return;
            next = t + 0.5f;
            if (LevelSelectionController.IsWorldMapScene)
            {
                if (missions.Count == 0)
                {
                    var all = new List<WorldTerritory3D>(UnityEngine.Object.FindObjectsOfType<WorldTerritory3D>());
                    all.Sort((x, y) => x.properties.IsWhiteHouse != y.properties.IsWhiteHouse ? (x.properties.IsWhiteHouse ? 1 : -1) : x.properties.terroristLevel != y.properties.terroristLevel ? x.properties.terroristLevel - y.properties.terroristLevel : string.CompareOrdinal(x.name, y.name));
                    foreach (var w in all)
                        if (w.properties != null && !string.IsNullOrEmpty(w.properties.campaignName) && !w.properties.isSecret && !w.name.ToLower().Contains("challenge") && !missions.Contains(w.properties.campaignName)) missions.Add(w.properties.campaignName);
                    if (missions.Count == 0) { next = t + 5f; return; }
                    try { File.WriteAllLines(F("missions.txt"), missions.ToArray()); } catch (Exception) { }
                    Seat.Log("training: " + missions.Count + " missions");
                    Choose();
                }
                Load(LevelSelectionController.CampaignScene, false); next = t + 6f; began = t + 6f; counted = false; tries = 0;
                return;
            }
            var scene = UnityEngine.SceneManagement.SceneManager.GetActiveScene().name;
            if (scene == LevelSelectionController.JoinScene) { if (!joined && !asked) { asked = true; JoinScreen.RequestJoin(0, PID.MyID, PlayerOptions.Instance.PlayerName); } return; }
            if (LevelSelectionController.IsMainMenuScene)
            {
                var all = PlayerProgress.Instance.saveSlots;
                int best = -1;
                for (int i = 0; i < all.Length; i++) if (all[i] != null && all[i].currentWorldMapProgress != null && !all[i].worldMapIsHardcoreCampaign && (best < 0 || all[i].WorldMapTurnCount > all[best].WorldMapTurnCount)) best = i;
                if (best < 0) { Needs = true; Seat.Log("training: a campaign must be begun first"); next = t + 60f; return; }
                GameState.Instance.currentWorldmapSave = all[best];
                HeroUnlockController.Initialize();
                asked = false;
                Load(LevelSelectionController.JoinScene, missions.Count == 0);
                next = t + 5f;
                return;
            }
            if (!LevelSelectionController.IsCampaignScene || !joined) return;
            if (missions.Count == 0) { Load(LevelSelectionController.WorldMapScene, true); next = t + 6f; return; }
            if (Seat.LevelName != missions[mission] + ":" + level && t > began)
            {
                Load(LevelSelectionController.CampaignScene, false); next = t + 6f; began = t + 6f; counted = false; tries = 0;
                return;
            }
            var campaign = LevelSelectionController.currentCampaign;
            if (campaign != null && campaign.levels != null && level >= campaign.Length && campaign.Length > 0)
            {
                Seat.Log("training: " + missions[mission] + " has " + campaign.Length + " levels, on to the next");
                ends[missions[mission]] = campaign.Length;
                Choose();
                Load(LevelSelectionController.CampaignScene, false); next = t + 6f; began = t + 6f; counted = false; tries = 0;
                return;
            }
            bool over = GameModeController.LevelFinished;
            // (a minute without getting anywhere new: that try is over, the next one may go better)
            bool stuck = b != null && t - began > 70f && t - b.newAt > 60f;
            if (stuck && !over && !counted) Seat.Log("training: stuck, tries again");
            if (!over && !counted && !stuck && t - began < 240f) return;
            if (!counted)
            {
                bool won = over && GameModeController.GetLevelResult() == LevelResult.Success;
                counted = true; tries++;
                Note(won, b);
                next = t + 1.5f;
                if (won) { level++; tries = 0; Score s; if (scores.TryGetValue(missions[mission] + ":" + level, out s) && s.won >= 2) Choose(); }
                else if (tries >= 8) { Choose(); tries = 0; }
                return;
            }
            if (b != null) { b.Far = 0; b.saved = 0; }
            Load(LevelSelectionController.CampaignScene, false);
            next = t + 4f; began = t + 4f; counted = false;
        }
    }
}
