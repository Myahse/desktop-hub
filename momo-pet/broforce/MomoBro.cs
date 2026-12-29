// Momo plays Broforce. This runs inside the game and answers one question, sixty times a second:
// which buttons now? The game keeps a seat for a computer player (BotBrain); only that seat is his.
//
// He sits in it only while Momo says so (a file he touches every second), only offline, and he lets go as soon as you
// press a key in the game. Nothing here talks to the internet. What he does and where he dies is
// written to %LOCALAPPDATA%\MomoPet\broforce, for Momo to tell and to learn from.
using System;
using System.Collections.Generic;
using System.IO;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using UnityEngine;

namespace Momo
{
    public static class Start
    {
        static bool up;
        // (called from a thread that is not the game's: only this may be done here)
        public static void Go()
        {
            Camera.onPreCull = (Camera.CameraCallback)Delegate.Combine(Camera.onPreCull, new Camera.CameraCallback(First));
        }
        static void First(Camera c)
        {
            if (up) return;
            up = true;
            Camera.onPreCull = (Camera.CameraCallback)Delegate.Remove(Camera.onPreCull, new Camera.CameraCallback(First));
            var g = new GameObject("Momo");
            UnityEngine.Object.DontDestroyOnLoad(g);
            g.AddComponent<Seat>();
        }
    }

    public struct Keys
    {
        public bool up, down, left, right, fire, jump, special, five;
    }

    /// Who sits in the seat, and the talk with Momo outside.
    public class Seat : MonoBehaviour
    {
        public static bool On;
        static string dir;
        static readonly Brain[] brains = new Brain[4];
        static bool taken, ran;
        float looked, wrote, began, touched, stepped;
        string scene = "";
        bool calm;
        int rate, sync;
        DateTime refused = DateTime.MinValue;
        static StreamWriter diary;

        void Awake()
        {
            dir = Path.Combine(Path.Combine(Environment.GetEnvironmentVariable("LOCALAPPDATA"), "MomoPet"), "broforce");
            Directory.CreateDirectory(dir);
            State("here");
            Log("let in; the game " + (Application.runInBackground ? "goes on" : "sleeps") + " behind other windows");
            // (a sign of life that goes on while the game sleeps behind other windows)
            var beat = new System.Threading.Thread(Beat);
            beat.IsBackground = true;
            beat.Start();
        }

        static volatile bool gone;
        void OnDestroy() { gone = true; Calm(false); if (diary != null) { diary.Close(); diary = null; } }

        static void Beat()
        {
            while (!gone)
            {
                try { Window1.Tend(On); if (Practice.On) Window1.Behind(); else Window1.Again(); } catch (Exception) { }
                try { File.WriteAllText(Path.Combine(dir, "alive"), ""); } catch (Exception) { }
                System.Threading.Thread.Sleep(3000);
            }
        }

        public static void Log(string s)
        {
            try
            {
                if (diary == null) diary = new StreamWriter(Path.Combine(dir, "diary.txt"),
#if DEV
                    true);
#else
                    false);
#endif
                //;
                diary.WriteLine(Time.realtimeSinceStartup.ToString("0.0") + " " + s);
                diary.Flush();
            }
            catch (Exception) { }
        }

        static void State(string s)
        {
            try { File.WriteAllText(Path.Combine(dir, "state.txt"), s); } catch (Exception) { }
        }

        public static string LevelName { get { return (LevelSelectionController.campaignToLoad ?? "") + ":" + LevelSelectionController.CurrentLevelNum; } }
        public static string Dir { get { return dir; } }

        // Behind other windows, or minimised, the game draws as fast as it can and takes several cores
        // for nothing: 60 pictures a second are enough there. In front it is as you set it.
        void Calm(bool on)
        {
            if (on == calm) return;
            if (on) { rate = Application.targetFrameRate; sync = QualitySettings.vSyncCount; QualitySettings.vSyncCount = 0; Application.targetFrameRate = 60; }
            else { QualitySettings.vSyncCount = sync; Application.targetFrameRate = rate; }
            calm = on;
        }

        void Update()
        {
            Calm(!Application.isFocused);
#if DEV
            if (Newer()) return;
            Record();
#endif
            try
            {
                if (Time.realtimeSinceStartup - looked > 0.5f)
                {
                    looked = Time.realtimeSinceStartup;
                    var f = new FileInfo(Path.Combine(dir, "play"));
                    bool asks = f.Exists && (DateTime.UtcNow - f.LastWriteTimeUtc).TotalSeconds < 5;
                    // (you took over: not again until he is asked again)
                    if (!asks) refused = DateTime.MinValue;
                    bool want = asks && refused == DateTime.MinValue && Connect.IsOffline;
                    if (want != On) Sit(want);
                    // (asked to train: a second word beside the first)
                    var g = new FileInfo(Path.Combine(dir, "practise"));
                    bool train = On && g.Exists && (DateTime.UtcNow - g.LastWriteTimeUtc).TotalSeconds < 5;
                    var h = new FileInfo(Path.Combine(dir, "watch"));
                    watched = On && h.Exists && (DateTime.UtcNow - h.LastWriteTimeUtc).TotalSeconds < 5;
                    if (train != Practice.On) { if (train) Practice.Begin(); else Practice.End(); }
                }
                if (watched && Time.realtimeSinceStartup - shown > 0.1f) Show();
                // your own hand on the keys, in the game
                if (First() < 0) began = Time.realtimeSinceStartup;
                // (not the keys that start the level)
                if (On && Application.isFocused && Window1.Front && Input.anyKeyDown && !Mouse() && Time.realtimeSinceStartup - began > 4f)
                {
                    refused = DateTime.UtcNow;
                    Sit(false);
                    State("yours");
                    Log("you took over");
                }
                if (Input.anyKey) touched = Time.realtimeSinceStartup;
                var now = UnityEngine.SceneManagement.SceneManager.GetActiveScene().name;
                if (now != scene) { scene = now; stepped = Time.realtimeSinceStartup; Log("scene " + scene); }
                if (On)
                {
                    if (Practice.On) { int m = First(); Practice.Step(m < 0 ? null : brains[m], First0() >= 0); }
                    else Between();
                    for (int i = 0; i < 4; i++)
                    {
                        var p = HeroController.players[i];
                        // (you are player one here; friends on the same PC keep their own hands)
                        if (p == null || !HeroController.IsPlayerPlaying(i)) continue;
                        if (brains[i] == null) { if (First() != i) continue; brains[i] = new Brain(i); }
                        // (a new level can bring a new player object, without the seat)
                        if (!p.UsingBotBrain || p.GetComponent<BotBrain>() == null) p.EnableBotBrain();
                        brains[i].Watch(p);
                    }
                }
                if (Time.realtimeSinceStartup - wrote > 1f && refused == DateTime.MinValue)
                {
                    wrote = Time.realtimeSinceStartup;
                    int n = First();
                    State(Practice.Needs ? "begin" : n < 0 ? (LevelSelectionController.IsWorldMapScene ? "map" : "menu") : (Practice.On ? "trains " : On ? "plays " : "level ") + LevelSelectionController.CurrentLevelNum + " " + (brains[n] == null ? "0 0 0" : brains[n].Score()) + (Practice.On ? " on " + LevelName : ""));
                }
            }
            catch (Exception e) { Log("oops " + e.Message); }
        }

        // The piece of the level around him, for his training room in Momo (only while that is open).
        bool watched; float shown;

        // A new enemy or weapon is shown on a card over the whole screen, and the game waits for a button. All the
        // rest sleeps meanwhile, his helper too: so it is the card's own question that gets his answer, after a
        // moment to look at it. (yours counts as always)
        static int card; static float cardAt;
        [MethodImpl(MethodImplOptions.NoInlining)]
        static bool Pressed(SkippableCutsceneControl me)
        {
            if (InputReader.SkipPressed()) return true;
            if (!On) return false;
            float now = Time.realtimeSinceStartup;
            if (card != me.GetInstanceID()) { card = me.GetInstanceID(); cardAt = now; Log("a card: " + me.name); }
            return now - cardAt > 1.5f;
        }
        void Show()
        {
            shown = Time.realtimeSinceStartup;
            int n = First();
            var b = n < 0 ? null : HeroController.players[n].character;
            if (b == null || Map.units == null) return;
            const int W = 48, H = 36;
            int c0 = Mathf.Clamp(Map.GetCollumn(b.X) - W / 2, 0, Mathf.Max(0, Map.GetMaxCollumns() - W)), r0 = Mathf.Clamp(Map.GetRow(b.Y) - H / 2, 0, Mathf.Max(0, Map.GetMaxRows() - H));
            var o = new System.Text.StringBuilder();
            var ci = System.Globalization.CultureInfo.InvariantCulture;
            Func<float, float, string> at = (x, y) => (x / 16f + 0.5f - c0).ToString("0.00", ci) + " " + (y / 16f + 0.5f - r0).ToString("0.00", ci) + ";";
            o.Append(at(b.X, b.Y)).Append('\n');
            foreach (var u in Map.units) if (brains[n] != null && brains[n].Foe(u, b)) o.Append(at(u.X, u.Y));
            o.Append('\n');
            foreach (var u in Map.units) { var q = u as RescueBro; if (q != null && !q.freed && q.health > 0) o.Append(at(q.X, q.Y)); }
            o.Append('\n');
            foreach (var f in Map.checkPoints) if (f != null && !f.activated) o.Append(at(f.X, f.Y));
            o.Append('\n');
            for (int r = r0 + H - 1; r >= r0; r--)
            {
                for (int c = c0; c < c0 + W; c++) o.Append(c >= Map.GetMaxCollumns() || r >= Map.GetMaxRows() ? '.' : Map.IsBlockSolid(c, r) ? '#' : Map.IsBlockLadder(c, r) ? 'H' : '.');
                o.Append('\n');
            }
            try { File.WriteAllText(Path.Combine(dir, "look.txt"), o.ToString()); } catch (Exception) { }
        }

        // What lies between two levels: joining, the world map, the scores. Your own keys come first there.
        void Between()
        {
            float t = Time.realtimeSinceStartup;
            if (t - stepped < 5f || t - touched < 5f) return;
            if (LevelSelectionController.IsWorldMapScene)
            {
                var h = Helicopter3D.instance;
                if (h == null || PauseController.Paused || WorldCamera.instance == null || WorldCamera.instance.IsAnimating) return;
                stepped = t + 15f;
                WorldTerritory3D best = null;
                float near = 1e9f;
                foreach (var w in UnityEngine.Object.FindObjectsOfType<WorldTerritory3D>())
                {
                    if (w.properties == null || !Fight(w.properties.state) || w.properties.isSecret || w.name.ToLower().Contains("challenge")) continue;
                    float d = Vector3.Angle(w.GetLandingPoint(), h.transform.position);
                    if (d < near) { near = d; best = w; }
                }
                if (best == null) { Log("no mission left on the map"); return; }
                Log("flies to " + best.name + " (" + best.properties.state + ")");
                h.LandAtPosition(best);
            }
            else if (UnityEngine.Object.FindObjectOfType<JoinScreen>() != null && First0() < 0)
            {
                stepped = t + 10f;
                Log("joins");
                JoinScreen.RequestJoin(0, PID.MyID, PlayerOptions.Instance.PlayerName);
            }
            else if (LevelOverScreen.instance != null && LevelOverScreen.instance.isActiveAndEnabled && LevelSelectionController.IsCampaignScene && GameModeController.LevelFinished)
            {
                stepped = t + 3f;
                Log("goes on");
                GameModeController.SendReady();
            }
        }

        // (a click brings the game to the front; it is no wish to play)
        static bool Mouse() { return Input.GetMouseButton(0) || Input.GetMouseButton(1) || Input.GetMouseButton(2); }

        static bool Fight(TerritoryState s)
        {
            switch (s)
            {
                case TerritoryState.TerroristBase:
                case TerritoryState.TerroristAirBase:
                case TerritoryState.Infested:
                case TerritoryState.InfestedTerroristBase:
                case TerritoryState.TerroristBurning:
                case TerritoryState.InfestedBurning:
                case TerritoryState.TerroristInfestedBurning:
                case TerritoryState.Hell:
                    return true;
            }
            return false;
        }

        /// somebody has joined (before there is a hero of his)
        static int First0()
        {
            for (int i = 0; i < 4; i++) if (HeroController.IsPlayerPlaying(i)) return i;
            return -1;
        }

        static int First()
        {
            for (int i = 0; i < 4; i++) if (HeroController.players[i] != null && HeroController.IsPlayerPlaying(i)) return i;
            return -1;
        }

        void Sit(bool on)
        {
            if (on) { Take(); ran = Application.runInBackground; Application.runInBackground = true; if (PauseController.pauseStatus == PauseStatus.MenuPause) PauseController.SetPause(PauseStatus.UnPaused); }
            else
            {
                for (int i = 0; i < 4; i++) if (brains[i] != null) { brains[i] = null; HeroController.UseBotBrain[i] = false; }
                // (behind your windows nobody would hold him then: the game waits)
                if (!Application.isFocused && First() >= 0 && PauseController.pauseStatus == PauseStatus.UnPaused) PauseController.SetPause(PauseStatus.MenuPause);
                else Application.runInBackground = ran;
            }
            On = on;
            began = Time.realtimeSinceStartup;
            Log(on ? "sits down" : "gets up");
        }

        // The game asks BotBrain.GetInput for the buttons of a computer player. From here on it asks us.
        static unsafe void Take()
        {
            if (taken) return;
            const System.Reflection.BindingFlags all = (System.Reflection.BindingFlags)62;
            var was = typeof(BotBrain).GetMethod("GetInput", all).MethodHandle;
            var now = typeof(Seat).GetMethod("Answer", all).MethodHandle;
            Lead(was, now);
            Lead(typeof(SkippableCutsceneControl).GetMethod("get_SkipButton", all).MethodHandle, typeof(Seat).GetMethod("Pressed", all).MethodHandle);
            taken = true;
        }

        static unsafe void Lead(RuntimeMethodHandle was, RuntimeMethodHandle now)
        {
            RuntimeHelpers.PrepareMethod(was);
            RuntimeHelpers.PrepareMethod(now);
            byte* p = (byte*)was.GetFunctionPointer();
            long to = now.GetFunctionPointer().ToInt64();
            // mov rax, to; jmp rax
            p[0] = 0x48; p[1] = 0xB8; *(long*)(p + 2) = to; p[10] = 0xFF; p[11] = 0xE0;
        }

#if DEV
        // Only in my own test build (build.cmd ... dev), never in what Momo carries: a newer helper is let in
        // while the game runs, and the level and every move are written down.
        float peeked;
        static int gridOf = -1; static string levelOf = "";
        static StreamWriter trace;
        float traced;
        public static Keys Did;
        bool Newer()
        {
            if (Time.realtimeSinceStartup - peeked < 1f) return false;
            peeked = Time.realtimeSinceStartup;
            var f = Path.Combine(dir, "new.dll");
            if (!File.Exists(f)) return false;
            var b = File.ReadAllBytes(f);
            File.Delete(f);
            var t = System.Reflection.Assembly.Load(b).GetType("Momo.Seat");
            if (On) Sit(false);
            Log("a newer helper takes over");
            if (trace != null) { trace.Close(); trace = null; }
            DestroyImmediate(gameObject);
            var g = new GameObject("Momo");
            DontDestroyOnLoad(g);
            g.AddComponent(t);
            return true;
        }
        void Record()
        {
            int n = First();
            if (n < 0 || Time.realtimeSinceStartup - traced < 0.1f) return;
            traced = Time.realtimeSinceStartup;
            var b = HeroController.players[n].character;
            if (b == null) return;
            if (gridOf != b.GetInstanceID())
            {
                gridOf = b.GetInstanceID();
                var o = new System.Text.StringBuilder();
                o.AppendLine("level " + LevelSelectionController.CurrentLevelNum + " hero " + HeroController.players[n].heroType + " at " + b.X + " " + b.Y);
                for (int r = Map.GetMaxRows() - 1; r >= 0; r--)
                {
                    for (int c = 0; c < Map.GetMaxCollumns(); c++) o.Append(Map.IsBlockLadder(c, r) ? 'H' : Map.IsBlockQuicksand(c, r) ? 'q' : !Map.IsBlockSolid(c, r) ? (r > 0 && !Map.IsBlockSolid(c, r - 1) && Physics.Raycast(new Vector3(c * 16f, r * 16f + 7.5f, 0), Vector3.down, 15.4f, Map.groundLayer | Map.platformLayer) ? '-' : '.') : Map.IsBlockInvulnerable(c, r) ? '@' : '#');
                    o.AppendLine(" " + r);
                }
                foreach (var u in Map.units) if (u != null) o.AppendLine("unit " + u.GetType().Name + " " + (int)(u.X / 16) + "," + (int)(u.Y / 16) + " side " + u.playerNum + " health " + u.health + " foe " + (brains[n] != null && brains[n].Foe(u, b)));
                foreach (var q in Map.checkPoints) if (q != null) o.AppendLine("flag " + (int)(q.transform.position.x / 16) + "," + (int)(q.transform.position.y / 16));
                File.WriteAllText(Path.Combine(dir, "level.txt"), o.ToString());
                if (levelOf != LevelName + Time.frameCount / 100000) { levelOf = LevelName; Directory.CreateDirectory(Path.Combine(dir, "levels")); var fl = Path.Combine(dir, "levels/" + LevelName.Replace(":", "_") + ".txt"); if (!File.Exists(fl)) File.WriteAllText(fl, o.ToString()); }
            }
            if (trace == null) trace = new StreamWriter(Path.Combine(dir, "trace.txt"), true);
            var k = Did;
            trace.WriteLine(traced.ToString("0.0") + " " + (b.X / 16).ToString("0.0") + "," + (b.Y / 16).ToString("0.0") + " v " + (int)b.xI + "," + (int)b.yI + " hp " + b.health + (b.IsOnGround() ? " ground " : " air ") + (k.left ? "L" : "") + (k.right ? "R" : "") + (k.up ? "U" : "") + (k.down ? "D" : "") + (k.jump ? "J" : "") + (k.fire ? "F" : "") + (k.special ? "S" : "") + (brains[n] == null ? "" : brains[n].Foes(b)) + " " + (brains[n] == null ? "" : brains[n].Doing));
            trace.Flush();
        }
#endif

        [MethodImpl(MethodImplOptions.NoInlining)]
        static void Answer(BotBrain me, ref bool up, ref bool down, ref bool left, ref bool right, ref bool fire, ref bool jump, ref bool special, ref bool five)
        {
            var k = new Keys();
            try
            {
                for (int i = 0; i < 4 && On; i++)
                    if (brains[i] != null && HeroController.players[i] != null && HeroController.players[i].gameObject == me.gameObject)
                        k = brains[i].Think(HeroController.players[i]);
            }
            catch (Exception e) { Log("oops " + e.GetType().Name + " " + e.Message + " " + (e.StackTrace ?? "").Split('\n')[0]); }
#if DEV
            Did = k;
#endif
            up = k.up; down = k.down; left = k.left; right = k.right; fire = k.fire; jump = k.jump; special = k.special; five = k.five;
        }
    }

    public class Brain
    {
        const float B = 16f; // a block
        readonly int me;
        TestVanDammeAnim bro;
        int level = -1, deaths;
        bool alive;
        TestVanDammeAnim seen;
        Vector2 at;
        float jumpUntil, jumpAgain, specialAt, saw, helpUntil;
        Vector2 stood;
        float stoodAt;
        public readonly Memory memory = new Memory();
        Routes looks, seenWay; float looked = -9f;
        List<Leg> way = new List<Leg>(); int step; float stepAt, jumpedAt = -9f; bool pressed; float runAt = -9f; Leg tried; float triedAt = -99f; readonly Dictionary<string, int> quick = new Dictionary<string, int>();
        Unit stubborn; int stubbornHealth; float stubbornAt; float ignore;
        public int saved, Far;
        readonly Dictionary<int, float> givenUp = new Dictionary<int, float>();
        string doing = ""; float restY, restAt;

        public Brain(int n)
        {
            me = n;
        }

        public string Doing { get { return doing + (step < way.Count ? " | " + Memory.Name(way[step]) + " > " + way[step].c + "," + way[step].r + "," + way[step].kind : " | -"); } }

        public string Foes(Unit b)
        {
            string s = " [";
            foreach (var u in Map.units) if (u != null && Mathf.Abs(u.X - b.X) < 260f && Mathf.Abs(u.Y - b.Y) < 40f && Foe(u, b)) s += (int)(u.X - b.X) + "," + (int)(u.Y - b.Y) + "," + Walls(b.X, u.X, b.Y + 6f) + " ";
            return s + "]";
        }

        public string Score() { return (bro == null ? 0 : (int)(bro.X / B)) + " " + Map.GetMaxCollumns() + " " + deaths; }

        void Does(string s) { if (s != doing) { doing = s; Seat.Log(s + (bro == null ? "" : " at " + (int)(bro.X / B) + "," + (int)(bro.Y / B))); } }

        static bool Solid(int c, int r) { return c < 0 || r >= 0 && r < Map.GetMaxRows() && Map.IsBlockSolid(c, r); }

        /// alive, and somebody he can hurt (the game decides who that is)
        public bool Foe(Unit u, Unit b)
        {
            return u != null && u != b && u.health > 0 && !u.IsHero && !(u is RescueBro) && !(u is Citizen) && (u is Mook || u.IsEnemy || u.playerNum < 0) && GameModeController.DoesPlayerNumDamage(me, u.playerNum);
        }

        /// nothing solid between two places on one line (one thin wall is let through: he shoots it away)
        static int Walls(float x0, float x1, float y)
        {
            int a = Map.GetCollumn(Mathf.Min(x0, x1)), b = Map.GetCollumn(Mathf.Max(x0, x1)), r = Map.GetRow(y), n = 0;
            for (int c = a + 1; c < b; c++) if (Solid(c, r)) n++;
            return n;
        }

        void Jump(ref Keys k, float hold)
        {
            float t = Time.time;
            if (t < jumpUntil) { k.jump = true; return; }
            if (t < jumpAgain) return;
            jumpUntil = t + hold;
            jumpAgain = jumpUntil + 0.06f;
            k.jump = true;
        }

        static void Go(ref Keys k, float d) { if (d > 0) k.right = true; else k.left = true; }

        /// Since when he has seen nothing new of the level (for his training).
        public float newAt; readonly HashSet<int> been = new HashSet<int>();
        public void Afresh() { been.Clear(); newAt = Time.realtimeSinceStartup; }

        /// Once a picture: is he still alive?
        public void Watch(Player p)
        {
            var b = p.character;
            if (b != null && been.Add((int)(b.X / 96f) * 1000 + (int)(b.Y / 96f))) newAt = Time.realtimeSinceStartup;
            if (b != null && b.health > 0 && Map.GetMaxCollumns() > 0) Far = Mathf.Max(Far, Mathf.Min(99, (int)(b.X / B * 100 / Map.GetMaxCollumns())));
            // (won, or the level is being changed: nobody died)
            if (GameModeController.LevelFinished && GameModeController.GetLevelResult() == LevelResult.Success || !LevelSelectionController.IsCampaignScene || Map.units == null || Map.units.Count == 0) { alive = false; return; }
            if (b != null) { if (alive && b == seen && b.health <= 0) { alive = false; Died(b); } else if (b.health > 0) { if (alive && seen != b) saved++; /* a prisoner freed: he goes on as that one */ alive = true; seen = b; at = new Vector2(b.X, b.Y); } }
            // (or gone altogether: blown to pieces, or fallen out of the level)
            else if (alive && seen == null) { alive = false; Died(null); }
        }

        public Keys Think(Player p)
        {
            var k = new Keys();
            float t = Time.time;
            var b = p.character;
            if (b != bro) { bro = b; stoodAt = t; if (b != null) p.GetComponent<BotBrain>().SetUnit(b); way.Clear(); step = 0; looks = null; if (b != null) Seat.Log("he is " + p.heroType + ", " + Seat.LevelName + ", speed " + b.speed + " jump " + b.jumpForce + " " + b.JUMP_TIME); }
            if (b == null) return k;
            if (b.health <= 0 || CutsceneController.InCutscene || PauseController.Paused) return k;
            if (level != LevelSelectionController.CurrentLevelNum) { level = LevelSelectionController.CurrentLevelNum; givenUp.Clear(); }
            memory.Open(Seat.LevelName);

            float x = b.X, y = b.Y, face = Mathf.Sign(b.transform.localScale.x);
            int c = Map.GetCollumn(x), r = Map.GetRow(y + 4f);
            // (on a crate or a body the game says "in the air")
            if (Mathf.Abs(b.yI) > 3f || Mathf.Abs(y - restY) > 1f) { restY = y; restAt = t; }
            // (but holding on to a wall he hangs still too: that is no ground)
            float beside = x - c * B;
            bool holds = beside > 0.8f && Solid(c + 1, r) || beside < -0.8f && Solid(c - 1, r);
            bool ground = b.IsOnGround() || t - restAt > (holds ? 0.8f : 0.15f) && b.actionState != ActionState.ClimbingLadder;
            // (a jump under way goes on)
            if (t < jumpUntil) k.jump = true;

            // 1. run from what is about to blow up
            foreach (var g in Map.grenades)
            {
                if (g == null) continue;
                float dx = g.transform.position.x - x, dy = g.transform.position.y - y;
                float wide = g.playerNum == me ? 30f : 52f; // (his own: only a close one)
                if (Mathf.Abs(dx) < wide && Mathf.Abs(dy) < 44f && (g.friendlyFire || GameModeController.DoesPlayerNumDamage(g.playerNum, me)))
                {
                    Does("runs from a grenade");
                    float d = dx > 0 ? -1 : 1;
                    if (Solid(c + (int)d, r) && Solid(c + (int)d, r + 1) || Edge(c, r, (int)d)) d = -d;
                    // (an abyss on both sides: straight up)
                    if (Edge(c, r, (int)d)) { Jump(ref k, 0.3f); return k; }
                    Go(ref k, d);
                    if (Solid(c + (int)d, r) || Mathf.Abs(dx) < 20f) Jump(ref k, 0.25f);
                    return k;
                }
            }

            // 2. who is there to shoot
            Unit foe = null; float near = 1e9f; int crowd = 0;
            foreach (var u in Map.units)
            {
                if (!Foe(u, b)) continue;
                float dx = u.X - x, dy = u.Y - y, d = Mathf.Abs(dx);
                if (d > 230f || Mathf.Abs(dy) > 90f) continue;
                if (d < 170f) crowd++;
                if (Mathf.Abs(dy) > 15f || Walls(x, u.X, y + 6f) > 1) continue;
                if (d < near) { near = d; foe = u; }
            }

            // 3. bullets that come at him
            foreach (var q in Map.projectiles)
            {
                if (q == null || q.firedBy == bro || !GameModeController.DoesPlayerNumDamage(q.playerNum, me)) continue;
                float dx = q.X - x, dy = q.Y - (y + 7f);
                if (Mathf.Abs(dx) < 66f && Mathf.Abs(dy) < 13f && dx * q.xI < 0 && ground && !Solid(c, r + 2)) { Does("jumps over a bullet"); Jump(ref k, 0.16f); break; }
            }

            // 4. where to, and the way there
            float gx, gy; string why;
            bool rungs = b.actionState == ActionState.ClimbingLadder;
            Plan(b, x, y, t, ground || rungs);
            Where(b, x, y, t, out gx, out gy, out why);
            float side = gx > x ? 1 : -1;
            if (step < way.Count) side = way[Mathf.Min(way.Count - 1, step + 2)].c * B > x ? 1 : -1;

            // 5. fight: look at him, shoot, and don't run into him
            if (foe != null)
            {
                if (foe != stubborn || foe.health < stubbornHealth) { stubborn = foe; stubbornHealth = foe.health; stubbornAt = t; }
                // (nothing he does hurts that one: on he goes)
                if (t - stubbornAt > 4f) { ignore = t + 5f; stubbornAt = t; }
                if (t < ignore) foe = null;
            }
            if (foe != null)
            {
                saw = t;
                float d = foe.X > x ? 1 : -1;
                Does("shoots " + foe.GetType().Name);
                bool edge = Edge(c, r, (int)d), rungs1 = b.actionState == ActionState.ClimbingLadder;
                if (face != d) Go(ref k, d);
                else k.fire = t % 0.7f < 0.62f;
                // forward, shooting: whoever stands still is hit. Up close a kick; not over an edge
                if (near > 46f && !edge && !Solid(c + (int)d, r) && !rungs1) Go(ref k, d);
                else if (near < 22f) { k.fire = false; k.five = t % 0.3f < 0.1f; }
                // (a big one is kept away from)
                if (foe.health > 5 && near < 70f && ground && !Edge(c, r, -(int)d) && t % 0.6f < 0.35f) { k.left = k.right = false; Go(ref k, -d); }
                if ((crowd >= 2 || foe.health > 5) && b.SpecialAmmo > 0 && face == d && near < 170f && near > 36f && t > specialAt) { specialAt = t + 2.2f; helpUntil = t + 0.12f; Seat.Log("special"); }
                if (t < helpUntil) k.special = true;
                // (hanging on a wall or in the air: on with it, or he drops back)
                if (!ground && step < way.Count) { var fire = k.fire; var sp = k.special; k.left = k.right = k.five = false; Follow(ref k, b, x, y, t, c, r, ground, face); k.fire = fire; k.special = sp; }
                stoodAt = t; stood = new Vector2(x, y);
                return k;
            }

            // the rope ladder of the helicopter: a jump and up
            if (why == "the helicopter" && Mathf.Abs(gx - x) < 40f && step >= way.Count)
            {
                Does("boards");
                if (Mathf.Abs(gx - x) > 3f) Go(ref k, gx - x);
                k.up = true;
                if (Mathf.Abs(gx - x) < 14f) Jump(ref k, 0.3f);
                return k;
            }

            // on a wall above an abyss without a plan: up, not down
            if (!ground && step >= way.Count && b.yI < 60f && holds && Edge(c, r, 0)) { Go(ref k, beside); k.up = true; Jump(ref k, 0.12f); return k; }

            // 7. on his way
            Does("goes to " + why);
            if ((new Vector2(x, y) - stood).magnitude > 20f) { stood = new Vector2(x, y); stoodAt = t; }
            if (step < way.Count)
            {
                Follow(ref k, b, x, y, t, c, r, ground, face);
                // (he died just ahead of here before: he shoots as he goes)
                if (ground && Danger(c + 4 * (int)side, r) && (way.Count <= step || way[step].how == 'w') && t - saw < 90f) k.fire = t % 0.5f < 0.3f;
                return k;
            }
            // there already: a cage opens when shot at
            if (Mathf.Abs(gx - x) < 40f && Mathf.Abs(gy - y) < 24f)
            {
                if (Mathf.Abs(gx - x) > 5f) Go(ref k, gx - x);
                k.fire = t % 0.6f < 0.4f;
                // (a cage that stays shut: a kick, then something stronger)
                if (t - goalMoved > 2f) { k.fire = false; k.five = t % 0.8f < 0.1f; }
                if (t - goalMoved > 4f && b.SpecialAmmo > 0 && t > specialAt) { specialAt = t + 3f; helpUntil = t + 0.12f; Seat.Log("special, for the cage"); }
                if (t < helpUntil) k.special = true;
            }
            else if (t - stoodAt > 0.6f) { Step(ref k, b, (int)side, c, r, ground, face, t); if (b.SpecialAmmo > 0 && t - stoodAt > 5f && t > specialAt) { specialAt = t + 4f; helpUntil = t + 0.12f; Seat.Log("special, nothing else helps"); } if (t < helpUntil) k.special = true; }
            return k;
        }

        /// Looks at the level again now and then, and picks the way.
        void Plan(TestVanDammeAnim b, float x, float y, float t, bool ground)
        {
            if (looks == null && ground && (step >= way.Count ? t - looked > 0.4f : t - looked > 2.5f)) { looked = t; looks = new Routes(b, memory); }
            if (looks == null || !looks.ready) return;
            if (looks.trouble != null) Seat.Log("oops " + looks.trouble);
            var l = looks; looks = null;
            // (in the middle of a jump the old way still counts)
            if (!ground && step < way.Count) return;
            seenWay = l;
            float gx, gy; string why;
            Where(b, x, y, t, out gx, out gy, out why);
            int gc = Map.GetCollumn(gx), gr = Map.GetRow(gy + 4f), node;
            if (l.Price(gc, gr, 1, out node) > 1e8f) node = l.Closest(gc, gr);
            bool had = step < way.Count; var old = had ? way[step] : new Leg();
            way = l.Way(node);
            step = 0;
            // (the very step he is trying: it goes on, and its time too, or he would never see that it fails)
            if (had && way.Count > 0 && old.how == way[0].how && old.dir == way[0].dir && old.c == way[0].c && old.r == way[0].r && old.fc == way[0].fc && old.fr == way[0].fr) return;
            stepAt = t; pressed = false;
        }

        /// The buttons for the step he is at.
        void Follow(ref Keys k, TestVanDammeAnim b, float x, float y, float t, int c, int r, bool ground, float face)
        {
            // further along already?
            for (int i = Mathf.Min(way.Count - 1, step + 5); i >= step; i--)
            {
                var g = way[i];
                bool there = g.kind == 0 ? (ground || i == way.Count - 1 && b.actionState == ActionState.ClimbingLadder) && g.c == c && g.r == r && Mathf.Abs(x - g.c * B) < 6f : g.kind == 3 ? g.c == c && (g.r == r || g.how == 'j') && b.actionState == ActionState.ClimbingLadder : !ground && g.c == c && r >= g.r && (x - g.c * B) * (g.kind == 1 ? -1 : 1) > 0.8f;
                // (kinds 1 and 2: only once he touches the wall, or he would kick off from the air)
                if (there) { step = i + 1; stepAt = t; pressed = false; break; }
            }
            if (step >= way.Count) return;
            var e = way[step];
            if (ground || e.fkind != 0 || !pressed) { tried = e; triedAt = t; }
            // the right wall, but lower than planned: up along it, instead of sliding down while waiting to get there
            if (!ground && pressed && (e.kind == 1 || e.kind == 2) && c == e.c && r < e.r && b.yI < 60f)
            {
                int to = e.kind == 1 ? -1 : 1;
                if ((x - c * B) * to > 0.8f && Solid(c + to, r) && t - stepAt < 4f) { Go(ref k, to); k.up = true; Jump(ref k, 0.12f); return; }
            }
            // it doesn't work: remember, and look again
            if (t - stepAt > (e.how == 'd' ? 5f : e.how == 'j' ? 2.2f : e.how == 's' ? 3.2f : 1.8f) || (ground && pressed && t - jumpedAt > 0.35f && (c != e.fc || r != e.fr || e.how == 's')))
            {
                // (one that goes wrong at once may be bad luck: the third time it counts)
                string name = Memory.Name(e);
                int times; quick.TryGetValue(name, out times); quick[name] = ++times;
                if (t - stepAt > 1.7f || times >= 3) { quick.Remove(name); memory.Failed(e); Seat.Log("didn't work: " + Memory.Name(e) + " to " + e.c + "," + e.r + ", is at " + c + "," + r); }
                way.Clear(); step = 0; pressed = false; looked = -9f; return;
            }
            // the place he wants to land on is gone (shot to pieces): look again
            if (ground && !pressed && e.kind == 0 && e.how != 'd' && (e.how != 's' || runAt < stepAt) && !Floor(e.c, e.r)) { way.Clear(); step = 0; looked = -9f; return; }
            float tx = e.c * B - x;
            switch (e.how)
            {
                case 'w': case 'o':
                    if (e.how == 'w' || tx * e.dir > 2f) Go(ref k, tx);
                    if (e.how == 'o' && !ground && y < e.r * B - 6f) { k.up = true; Jump(ref k, 0.12f); }
                    break;
                case 'f':
                    if (e.dir == 0) break;
                    if (ground) Go(ref k, e.dir); else if (Mathf.Abs(tx) > 3f) Go(ref k, tx);
                    break;
                case 'b':
                    if (ground || (x - e.c * B) * e.dir < -7f) Go(ref k, e.dir); else Go(ref k, -e.dir);
                    break;
                case 'd':
                    if (!Solid(e.c, e.r) && !Solid(e.c, e.r + 1)) Go(ref k, tx);
                    else if (Solid(e.c, e.r) || !ground) { if (face != e.dir) Go(ref k, e.dir); k.fire = t % 0.5f < 0.42f; }
                    // (the upper one of the two: a hop, shooting)
                    else { if (face != e.dir) Go(ref k, e.dir); k.fire = true; Jump(ref k, 0.1f); }
                    break;
                case 'c':
                    Go(ref k, e.dir); k.up = true;
                    Jump(ref k, 0.12f);
                    break;
                case 'l':
                    if (Mathf.Abs(x - e.c * B) > 3f && b.actionState != ActionState.ClimbingLadder) Go(ref k, e.c * B - x);
                    if (e.dir >= 0) k.up = true; else k.down = true;
                    break;
                case 's':
                    float ran = (x - e.fc * B) * e.dir;
                    if (!pressed)
                    {
                        // back, two taps, off; the jump at the very edge
                        if (runAt < stepAt) { if (ran > -26f) { Go(ref k, -e.dir); if (t - stepAt < 0.9f) break; } runAt = t; }
                        float since = t - runAt;
                        if (since < 0.06f || since > 0.12f) Go(ref k, e.dir);
                        // (something in the way right at the edge: from there)
                        if (ran < 5f && !(since > 0.3f && ran > -6f && Mathf.Abs(b.xI) < 5f)) break;
                        pressed = true; jumpedAt = t; jumpUntil = t + 0.3f; jumpAgain = jumpUntil + 0.05f;
                    }
                    if (t < jumpUntil) k.jump = true;
                    if (((e.fc + e.dir * e.stop) * B - x) * e.dir > 2f) Go(ref k, e.dir);
                    break;
                case 'j':
                    float off = x - e.fc * B, aim = (e.fc + e.dir * e.stop) * B - x;
                    if (!pressed)
                    {
                        if (e.fkind == 0 && Mathf.Abs(off) > (e.stop == 1 ? 2.5f : 5f)) { Go(ref k, -off); break; }
                        if (!ground && e.fkind == 0) break;
                        pressed = true; jumpedAt = t; jumpUntil = t + (e.high ? 0.3f : 0.03f); jumpAgain = jumpUntil + 0.05f;
                    }
                    if (t < jumpUntil) k.jump = true;
                    if (aim * e.dir > 2f && (e.stop > 1 || t - jumpedAt > 0.17f)) Go(ref k, e.dir);
                    // (a ladder is caught with up)
                    if (e.kind == 3 && t - jumpedAt > 0.15f && Mathf.Abs(x - e.c * B) < 9f) { k.up = true; if (Mathf.Abs(x - e.c * B) < 5f) { k.left = k.right = false; } }
                    break;
            }
        }

        /// One step to that side: over walls, over holes.
        void Step(ref Keys k, TestVanDammeAnim b, int d, int c, int r, bool ground, float face, float t)
        {
            int h = 0;
            while (h < 9 && (Solid(c + d, r + h) || h == 0 && Solid(c + d, r + 1))) h++;
            Go(ref k, d);
            if (h > 0)
            {
                // something above his head stops him: shoot the wall instead
                bool lid = Solid(c, r + 2) || h > 1 && Solid(c, r + 3);
                if (lid || h >= 9) { k.fire = t % 0.6f < 0.5f; return; }
                k.up = true;
                Jump(ref k, 0.32f);
                return;
            }
            // (an abyss too wide to jump: not without thinking a while)
            bool wide = true;
            for (int i = 1; i <= 5 && wide; i++) wide = Edge(c, r, d * i);
            if (t - stoodAt < (wide ? 5f : ground && Edge(c, r, d) ? 2.5f : 0f)) { k.left = k.right = false; return; }
            if (ground && Edge(c, r, d)) Jump(ref k, 0.4f);
            if (b.IsInQuicksand()) Jump(ref k, 0.3f);
        }

        /// something there to stand on, now
        static bool Floor(int c, int r)
        {
            return Solid(c, r - 1) || r < Map.GetMaxRows() && r > 0 && (Map.IsBlockLadder(c, r) || Map.IsBlockLadder(c, r - 1)) || Physics.Raycast(new Vector3(c * B, r * B + 7.5f, 0), Vector3.down, 18f, Map.groundLayer | Map.platformLayer);
        }

        /// No ground at all below the next column: a hole to fall in.
        static bool Edge(int c, int r, int d)
        {
            for (int i = r + 1; i >= 0; i--) if (Solid(c + d, i)) return false;
            return true;
        }

        bool Danger(int c, int r) { return memory.Deadly(c, r); }

        // One goal at a time: the helicopter, a prisoner he can get to, the next flag, the devil at the end
        // (when he falls, the helicopter comes), whoever is left.
        BroforceObject goal; string goalWhy = ""; float goalAt, goalBest, goalMoved;

        void Where(TestVanDammeAnim b, float x, float y, float t, out float gx, out float gy, out string why)
        {
            var heli = Map.newestHelicopter;
            if (heli != null && !heli.DroppingHeroesOff && heli.hasBeenCalledDown) { goal = null; var rope = heli.lowestLadderPart; gx = rope != null ? rope.transform.position.x : heli.X; gy = rope != null ? rope.transform.position.y - 40f : heli.Y - 120f; why = "the helicopter"; return; }
            var g = goal;
            bool good = g != null && t < goalAt + 2f;
            var bro1 = g as RescueBro; var flag = g as CheckPoint; var unit = g as Unit;
            if (bro1 != null && (bro1.freed || bro1.health <= 0) || flag != null && flag.activated || unit != null && unit.health <= 0) good = false;
            if (!good) { var was = goal; Choose(b, x, y, t); if (goal != was) { goalBest = 1e9f; goalMoved = t; } goalAt = t; }
            if (goal != null)
            {
                // no nearer for a long while: something else first
                float far = Mathf.Abs(goal.X - x) + Mathf.Abs(goal.Y - y);
                if (far < goalBest - 12f) { goalBest = far; goalMoved = t; }
                if (t - goalMoved > (goal is RescueBro ? 8f : 9f)) { Seat.Log("gives up " + goalWhy + " " + Map.GetCollumn(goal.X) + "," + Map.GetRow(goal.Y) + " at " + Map.GetCollumn(x) + "," + Map.GetRow(y)); givenUp[goal.GetInstanceID()] = t + 25f; goal = null; }
            }
            if (goal != null) { gx = goal.X; gy = goal.Y; why = goalWhy; return; }
            gx = x + 400f; gy = y; why = "the right";
        }

        bool Off(BroforceObject o, float t) { float until; return givenUp.TryGetValue(o.GetInstanceID(), out until) && t < until; }
        float Much(BroforceObject o, float x, float y)
        {
            int node;
            float v = seenWay == null ? 1e9f : seenWay.Price(Map.GetCollumn(o.X), Map.GetRow(o.Y + 4f), 1, out node);
            return v < 1e8f ? v : 300f + (Mathf.Abs(o.X - x) + Mathf.Abs(o.Y - y)) / B * 2f;
        }

        void Choose(TestVanDammeAnim b, float x, float y, float t)
        {
            goal = null;
            float least = 120f;
            foreach (var u in Map.units)
            {
                var q = u as RescueBro;
                if (q == null || q.freed || q.health <= 0 || Off(q, t)) continue;
                float v = Much(q, x, y);
                if (v < least) { least = v; goal = q; goalWhy = "a prisoner"; }
            }
            if (goal != null) return;
            least = 1e9f;
            foreach (var f in Map.checkPoints)
            {
                if (f == null || f.activated || Off(f, t) || f.X < x - 160f) continue;
                float v = Much(f, x, y);
                if (v < least) { least = v; goal = f; goalWhy = "the flag"; }
            }
            if (goal != null) return;
            foreach (var u in Map.units)
            {
                if (!Foe(u, b) || Off(u, t)) continue;
                float v = Much(u, x, y) - (u is Satan ? 1000f : 0);
                if (v < least) { least = v; goal = u; goalWhy = u is Satan ? "the devil" : "the ones left"; }
            }
        }

        void Died(TestVanDammeAnim b)
        {
            deaths++;
            int c = Map.GetCollumn(at.x), r = Map.GetRow(at.y + 4f);
            Seat.Log("died at " + c + "," + r + " while: " + doing);
            memory.Died(c, Mathf.Max(0, r));
            // the move that brought him there: a fall out of the level is its fault, a bullet perhaps
            if (r < 1 && Time.time - triedAt < 6f || Time.time - triedAt < 1f) memory.Failed(tried);
            if (r < 1 && Time.time - triedAt < 6f) memory.Failed(tried);
            way.Clear(); looks = seenWay = null;
        }
    }
}
