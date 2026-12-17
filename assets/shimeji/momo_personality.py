"""Momo's personality: his own actions.xml and behaviors.xml, built from the standard Shimeji
config (reference/default-*.xml) so every difference is spelled out here.

  python -I momo_personality.py

Who Momo is:
- Curious: walks over to your pointer and sits looking up at it; looks around a lot.
- Playful: hops about, gets the zoomies (dashes across the screen, tumbles).
- Sleepy: takes real naps, but his everyday sits are short — he doesn't stay still long.
- An explorer: loves the window you're using — jumps onto it, sits on its edges with
  his legs dangling, climbs its sides.
- Gentle: never carries or throws your windows; only rarely makes a copy of himself.
- After being thrown: dizzy — bounces, sits, head spinning, then shakes it off.
- Window-curious: when a window comes to the front he startles, looks at it, then goes to
  see it or jumps up onto it. He watches windows you drag about, and if you yank the
  window he's standing on he's thrown off it (and gets dizzy). These reactions are started
  by our engine (window events); in Shijima-Qt he still jumps onto windows on his own.
- Fidgety like a real red panda: stands up on his hind legs to look around, scratches his
  ear, washes his face, yawns and stretches into a play bow. He sits down, lies down and
  gets up with in-between poses instead of snapping from one to the other.
- Alive when still: he breathes, blinks, swishes his tail, and snores little z's when he naps.
  He walks with a real six-step trot and runs with a four-step gallop
  (the momo_*.png frames from draw_momo.py).

Writes pack/img/Momo/conf/actions.xml and behaviors.xml.
"""
import os
import re

HERE = os.path.dirname(os.path.abspath(__file__))
REF = os.path.join(HERE, 'reference')
OUT = os.path.join(HERE, 'pack', 'img', 'Momo', 'conf')

COND_NEAR_POINTER = ('#{Math.abs(mascot.environment.cursor.x-mascot.anchor.x) &lt; 600 &amp;&amp; '
                     'Math.abs(mascot.environment.cursor.x-mascot.anchor.x) &gt; 80 &amp;&amp; '
                     'Math.abs(mascot.environment.cursor.y-mascot.anchor.y) &lt; 300}')
def esc(x):
    return x.replace('&', '&amp;').replace('<', '&lt;').replace('>', '&gt;')


IE = 'mascot.environment.activeIE'
WA = 'mascot.environment.workArea'
LEFT_OK = f'({IE}.left-50 > {WA}.left+40)'
RIGHT_OK = f'({IE}.right+50 < {WA}.right-40)'
# beside the window, on the free side nearer to him
BESIDE = esc(f'${{{LEFT_OK} && ({IE}.right+50 > {WA}.right-40 || Math.abs(mascot.anchor.x-{IE}.left) < '
             f'Math.abs(mascot.anchor.x-{IE}.right)) ? {IE}.left-50 : {IE}.right+50}}')
CAN_JUMP_ON = esc(f'#{{{IE}.visible && {IE}.top > {WA}.top+150 && {IE}.top < mascot.anchor.y-60 && '
                  f'{IE}.width > 200 && ({LEFT_OK} || {RIGHT_OK})}}')
WIN_VISIBLE = f'#{{{IE}.visible}}'
WIN_CENTRE = f'({IE}.left+{IE}.width/2)'
ON_GROUND = '${mascot.environment.floor.isOn(mascot.anchor) || mascot.environment.activeIE.topBorder.isOn(mascot.anchor)}'

MOMO_ACTIONS = '''
		<!-- ===== Momo's own moves ===== -->

		<!-- Curious: over to the pointer, says hello, then sits looking up at it -->
		<Action Name="VisitPointer" Type="Sequence" Loop="false">
			<ActionReference Name="Walk" TargetX="${mascot.environment.cursor.x + (mascot.environment.cursor.x &lt; mascot.anchor.x ? 60 : -60)}" />
			<ActionReference Name="Look" LookRight="${mascot.environment.cursor.x &gt; mascot.anchor.x}" />
			<ActionReference Name="WaveHello" />
			<ActionReference Name="SitAndLookAtMouse" Duration="${80+Math.random()*120}" />
			<ActionReference Name="SitAndSpinHeadAction" />
		</Action>

		<!-- Curious: looks one way, then the other, then up -->
		<Action Name="Peek" Type="Sequence" Loop="false">
			<ActionReference Name="Look" LookRight="false" />
			<ActionReference Name="Stand" Duration="${15+Math.random()*25}" />
			<ActionReference Name="Look" LookRight="true" />
			<ActionReference Name="Stand" Duration="${15+Math.random()*25}" />
			<ActionReference Name="Look" LookRight="${Math.random() &lt; 0.5}" />
			<ActionReference Name="SitAndLookUp" Duration="${40+Math.random()*60}" />
		</Action>

		<!-- Playful: three little hops, landing with a bounce -->
		<Action Name="HopAbout" Type="Sequence" Loop="false">
			<ActionReference Name="Jumping" TargetX="${mascot.anchor.x + (mascot.lookRight ? 60 : -60)}" TargetY="${mascot.anchor.y}" VelocityParam="10" />
			<ActionReference Name="Bouncing" />
			<ActionReference Name="Jumping" TargetX="${mascot.anchor.x + (mascot.lookRight ? 60 : -60)}" TargetY="${mascot.anchor.y}" VelocityParam="10" />
			<ActionReference Name="Bouncing" />
			<ActionReference Name="Jumping" TargetX="${mascot.anchor.x + (mascot.lookRight ? 80 : -80)}" TargetY="${mascot.anchor.y}" VelocityParam="12" />
			<ActionReference Name="Bouncing" />
		</Action>

		<!-- Playful: the zoomies — dash one way, bounce, dash back, tumble, sit -->
		<Action Name="Zoomies" Type="Sequence" Loop="false">
			<ActionReference Name="Dash" TargetX="${mascot.environment.workArea.left+120+Math.random()*(mascot.environment.workArea.width/2-120)}" />
			<ActionReference Name="Bouncing" />
			<ActionReference Name="Dash" TargetX="${mascot.environment.workArea.right-120-Math.random()*(mascot.environment.workArea.width/2-120)}" />
			<ActionReference Name="Tripping" />
			<ActionReference Name="Sit" Duration="${40+Math.random()*60}" />
		</Action>

		<!-- Sleepy: a real nap -->
		<Action Name="Nap" Type="Sequence" Loop="false">
			<ActionReference Name="Sit" Duration="${30+Math.random()*30}" />
			<ActionReference Name="SitYawn" Duration="${25+Math.random()*15}" />
			<ActionReference Name="Sprawl" Duration="${750+Math.random()*1500}" />
			<ActionReference Name="SitAndLookUp" Duration="${30+Math.random()*40}" />
		</Action>

		<!-- After being thrown: dizzy (spiral eyes, stars), then shakes it off -->
		<Action Name="DizzySit" Type="Stay" BorderType="Floor">
			<Animation>
DIZZY_POSES
			</Animation>
		</Action>
		<Action Name="Dizzy" Type="Sequence" Loop="false">
			<ActionReference Name="Bouncing" />
			<ActionReference Name="DizzySit" Duration="${70+Math.random()*50}" />
			<ActionReference Name="SitAndSpinHeadAction" />
			<ActionReference Name="Sit" Duration="${40+Math.random()*40}" />
		</Action>
'''

WINDOW_ACTIONS = f'''
		<!-- ===== Momo and your windows ===== -->

		<!-- A window came to the front: a startled hop, then he looks at it -->
		<Action Name="NoticeWindow" Type="Sequence" Loop="false">
			<ActionReference Name="Look" LookRight="${{{WIN_CENTRE} &gt; mascot.anchor.x}}" />
			<ActionReference Name="Bouncing" />
			<ActionReference Name="SitAndLookUp" Duration="${{40+Math.random()*50}}" />
		</Action>

		<!-- A window is being dragged about: he sits and watches it -->
		<Action Name="WatchWindow" Type="Sequence" Loop="false">
			<ActionReference Name="Look" LookRight="${{{WIN_CENTRE} &gt; mascot.anchor.x}}" />
			<ActionReference Name="SitAndLookUp" Duration="${{50+Math.random()*60}}" />
		</Action>

		<!-- Curious: trots over under the window and looks up at it -->
		<Action Name="GoSeeWindow" Type="Sequence" Loop="false">
			<ActionReference Name="Run" TargetX="${{Math.max({WA}.left+64, Math.min({WA}.right-64, {WIN_CENTRE}-80+Math.random()*160))}}" />
			<ActionReference Name="Look" LookRight="${{{WIN_CENTRE} &gt; mascot.anchor.x}}" />
			<ActionReference Name="SitAndLookUp" Duration="${{60+Math.random()*80}}" />
		</Action>

		<!-- Explorer: runs beside the window, crouches, and leaps up onto it -->
		<Action Name="JumpOnWindow" Type="Sequence" Loop="false">
			<ActionReference Name="Run" TargetX="{BESIDE}" />
			<ActionReference Name="Look" LookRight="${{mascot.anchor.x &lt; {IE}.left}}" />
			<ActionReference Name="SitAndLookUp" Duration="${{15+Math.random()*20}}" />
			<ActionReference Name="Jumping" TargetX="${{mascot.anchor.x &lt; {IE}.left ? {IE}.left+30 : {IE}.right-30}}" TargetY="${{{IE}.top}}" VelocityParam="18" />
			<ActionReference Name="Bouncing" />
		</Action>

		<!-- The window he stood on was yanked: he flies off it -->
		<Action Name="ShakenOff" Type="Sequence" Loop="false">
			<ActionReference Name="Falling" InitialVX="${{{IE}.dx*1.2}}" InitialVY="${{{IE}.dy*1.2-8}}" />
			<ActionReference Name="Bouncing" />
		</Action>
'''

WINDOW_BEHAVIORS = f'''<Behavior Name="NoticeWindow" Frequency="0" Hidden="true">
			<NextBehavior Add="false">
				<BehaviorReference Name="JumpOnWindow" Frequency="200" Condition="{CAN_JUMP_ON}" />
				<BehaviorReference Name="GoSeeWindow" Frequency="120" Condition="{WIN_VISIBLE}" />
				<BehaviorReference Name="Peek" Frequency="40" />
			</NextBehavior>
		</Behavior>
		<Behavior Name="WatchWindow" Frequency="0" Hidden="true">
			<NextBehavior Add="false">
				<BehaviorReference Name="JumpOnWindow" Frequency="100" Condition="{CAN_JUMP_ON}" />
				<BehaviorReference Name="GoSeeWindow" Frequency="80" Condition="{WIN_VISIBLE}" />
				<BehaviorReference Name="Peek" Frequency="60" />
			</NextBehavior>
		</Behavior>
		<Behavior Name="GoSeeWindow" Frequency="0" Hidden="true">
			<NextBehavior Add="false">
				<BehaviorReference Name="JumpOnWindow" Frequency="300" Condition="{CAN_JUMP_ON}" />
				<BehaviorReference Name="Peek" Frequency="80" />
				<BehaviorReference Name="HopAbout" Frequency="60" />
			</NextBehavior>
		</Behavior>
		<Behavior Name="ShakenOff" Frequency="0" Hidden="true">
			<NextBehavior Add="true">
				<BehaviorReference Name="Dizzy" Frequency="2500" Condition="{ON_GROUND}" />
			</NextBehavior>
		</Behavior>'''

MOMO_BEHAVIORS_GROUND = f'''
			<!-- Momo: curious, playful, sleepy -->
			<Behavior Name="VisitPointer" Frequency="320" Condition="{COND_NEAR_POINTER}" />
			<Behavior Name="Peek" Frequency="150" />
			<Behavior Name="HopAbout" Frequency="170" />
			<Behavior Name="Nap" Frequency="45" />
			<Behavior Name="Periscope" Frequency="90" />
			<Behavior Name="Scratch" Frequency="60" />
			<Behavior Name="Groom" Frequency="55" />
			<Behavior Name="StretchYawn" Frequency="55" />
'''

MOMO_BEHAVIORS_FLOOR = f'''
			<!-- Momo: the zoomies (on the floor only: he needs room) -->
			<Behavior Name="Zoomies" Frequency="60" />
'''

THROWN = f'''<Behavior Name="Thrown" Frequency="0" Hidden="true">
			<NextBehavior Add="true">
				<BehaviorReference Name="Dizzy" Frequency="2500" Condition="{ON_GROUND}" />
			</NextBehavior>
		</Behavior>
		<Behavior Name="Dizzy" Frequency="0" Hidden="true" />'''

# Frequencies that change: more exploring, less sitting about, gentle with your windows.
FREQUENCIES = {
    'SitDown': 120,
    'SplitIntoTwo': 3,
    'PullUpShimeji': 3,
    'JumpOnIELeftWall': 140,
    'JumpOnIERightWall': 140,
    'SitOnTheLeftEdgeOfIE': 150,
    'SitOnTheRightEdgeOfIE': 150,
    'ClimbAlongWall': 80,
    'WalkAndGrabBottomLeftWall': 55,
    'WalkAndGrabBottomRightWall': 55,
    # on the ceiling he'd rather let go than crawl the whole way
    'ClimbAlongCeiling': 45,
    'FallFromCeiling': 110,
    'ThrowIEFromLeft': 0,
    'ThrowIEFromRight': 0,
    'WalkAndThrowIEFromRight': 0,
    'WalkAndThrowIEFromLeft': 0,
}


def pose(img, dur, vx=0, anchor='64,128', vy=0):
    return '\t\t\t\t<Pose Image="/%s.png" ImageAnchor="%s" Velocity="%d,%d" Duration="%d" />' % (img, anchor, vx, vy, dur)


def cycle(steps, vx=0, anchor='64,128', vy=0):
    return '\n'.join(pose(img, d, vx, anchor, vy) for img, d in steps)


IDLE = [('momo_idle1', 40), ('momo_idle2', 30), ('momo_idle1', 30), ('momo_idle3', 30), ('momo_idle1', 20),
        ('momo_idleblink', 3), ('momo_idle1', 40), ('momo_idle2', 30), ('momo_idlelook', 40),
        ('momo_idleblink', 3), ('momo_idle1', 20)]
SIT = [('shime11', 40), ('momo_sit2', 35), ('shime11', 30), ('momo_sit3', 35), ('momo_sitblink', 3),
       ('shime11', 40), ('momo_sit2', 30), ('momo_sitblink', 3)]
LOOKUP = [('shime26', 40), ('momo_lookup2', 35), ('shime26', 30), ('momo_lookupblink', 3), ('shime26', 40),
          ('momo_lookup2', 30), ('momo_lookupblink', 3)]
WALK = [('momo_walk%d' % i, 3) for i in range(1, 7)]
RUN = [('momo_run%d' % i, 2) for i in range(1, 5)]
DASH = [('momo_run%d' % i, 1) for i in range(1, 5)]
NAP = [('momo_nap1', 25), ('momo_nap2', 25), ('momo_nap3', 25), ('momo_nap4', 25)]
CLIMB = [('momo_climb%d' % i, 4) for i in range(1, 7)]
WALL_HOLD = [('momo_wallhold', 60), ('momo_wallblink', 3), ('momo_wallhold', 40), ('momo_wallblink', 3)]
CEIL = [('momo_ceil%d' % i, 4) for i in range(1, 7)]
CEIL_HOLD = [('momo_ceilhold1', 30), ('momo_ceilhold2', 30), ('momo_ceilhold1', 30), ('momo_ceilblink', 3)]
CREEP = [('momo_creep%d' % i, 5) for i in (1, 2, 3, 4, 1, 2, 3, 4)]
FALL = [('momo_fall%d' % i, 2) for i in range(1, 5)]
LAND = [('momo_land1', 3), ('momo_land2', 3), ('momo_land3', 3), ('momo_land4', 4)]
DANGLE = [('momo_dangle%d' % i, 5) for i in range(1, 7)]
SPIN = [('momo_spin%d' % i, 4) for i in range(1, 9)] + [('momo_spin1', 6)]
DIZZY = [('momo_dizzy%d' % i, 4) for i in range(1, 5)]
# held up by the pointer: hangs, sways, blinks, kicks now and then (about 11 s, then he wriggles free)
RESIST = ([('momo_held0', 30), ('momo_heldsway1', 10), ('momo_held0', 10), ('momo_heldsway2', 10), ('momo_held0', 20),
           ('momo_heldblink', 3)] + [('momo_kick1', 4), ('momo_kick2', 4), ('momo_kick3', 4)] * 2
          + [('momo_held0', 40), ('momo_heldsway1', 10), ('momo_heldblink', 3), ('momo_held0', 30)]
          + [('momo_kick1', 3), ('momo_kick2', 3), ('momo_kick3', 3)] * 3 + [('momo_held0', 10)])

NEW_MOVES = '''
		<!-- ===== Momo's fidgets and transitions ===== -->
		<Action Name="SitDownMove" Type="Animate" BorderType="Floor">
			<Animation>
%s
			</Animation>
		</Action>
		<Action Name="StandUpMove" Type="Animate" BorderType="Floor">
			<Animation>
%s
			</Animation>
		</Action>
		<Action Name="LieDownMove" Type="Animate" BorderType="Floor">
			<Animation>
%s
			</Animation>
		</Action>
		<Action Name="RiseUp" Type="Animate" BorderType="Floor">
			<Animation>
%s
			</Animation>
		</Action>
		<Action Name="LookAroundUpright" Type="Stay" BorderType="Floor">
			<Animation>
%s
			</Animation>
		</Action>
		<Action Name="Scratching" Type="Stay" BorderType="Floor">
			<Animation>
%s
			</Animation>
		</Action>
		<Action Name="Grooming" Type="Stay" BorderType="Floor">
			<Animation>
%s
			</Animation>
		</Action>
		<Action Name="Stretching" Type="Stay" BorderType="Floor">
			<Animation>
%s
			</Animation>
		</Action>
		<Action Name="WaveHello" Type="Animate" BorderType="Floor">
			<Animation>
%s
			</Animation>
		</Action>
		<Action Name="SitYawn" Type="Stay" BorderType="Floor">
			<Animation>
%s
			</Animation>
		</Action>

		<!-- Stands up tall on his hind legs and looks around -->
		<Action Name="Periscope" Type="Sequence" Loop="false">
			<ActionReference Name="RiseUp" />
			<ActionReference Name="LookAroundUpright" Duration="${70+Math.random()*60}" />
			<ActionReference Name="RiseUp" />
		</Action>
		<Action Name="Scratch" Type="Sequence" Loop="false">
			<ActionReference Name="Scratching" Duration="${30+Math.random()*30}" />
			<ActionReference Name="Sit" Duration="${30+Math.random()*30}" />
		</Action>
		<Action Name="Groom" Type="Sequence" Loop="false">
			<ActionReference Name="Grooming" Duration="${40+Math.random()*40}" />
			<ActionReference Name="Sit" Duration="${30+Math.random()*20}" />
		</Action>
		<Action Name="StretchYawn" Type="Sequence" Loop="false">
			<ActionReference Name="Stretching" Duration="${60+Math.random()*20}" />
			<ActionReference Name="Stand" Duration="${20+Math.random()*20}" />
		</Action>
''' % (cycle([('momo_tosit1', 3), ('momo_tosit2', 3)]), cycle([('momo_tosit2', 3), ('momo_tosit1', 3)]),
       cycle([('momo_land2', 4)]), cycle([('momo_rise', 4)]),
       cycle([('momo_upright1', 30), ('momo_upright3', 15), ('momo_uprightblink', 3), ('momo_upright2', 35),
              ('momo_upright3', 15), ('momo_uprightblink', 3)]),
       cycle([('momo_scratch1', 2), ('momo_scratch2', 2)]),
       cycle([('momo_groom1', 4), ('momo_groom2', 4)]),
       cycle([('momo_bow', 15), ('momo_bowyawn', 35), ('momo_bow', 15)]),
       cycle([('momo_idleblink', 6), ('momo_idle1', 10)]),
       cycle([('momo_sityawn', 30)]))

SITTING = {'Sit', 'SitAndLookUp', 'SitAndLookAtMouse', 'SitAndSpinHeadAction', 'DizzySit', 'Scratching', 'Grooming', 'SitYawn'}
LYING = {'Sprawl'}


def add_transitions(xml):
    """In every simple sequence, sit down / stand up / lie down with in-between poses."""
    def fix(m):
        head, body, tail = m.group(1), m.group(2), m.group(3)
        if re.search(r'<Action[ >]', body):
            return m.group(0)
        out, state = [], 'stand'
        for line in body.split('\n'):
            r = re.search(r'<ActionReference Name="([^"]+)"', line)
            if r:
                name = r.group(1)
                new = 'sit' if name in SITTING else 'lie' if name in LYING else 'stand'
                ind = line[:len(line) - len(line.lstrip())]
                if new != state:
                    if state == 'lie' or new == 'lie':
                        out.append(ind + '<ActionReference Name="LieDownMove" />')
                        if new == 'sit':
                            out.append(ind + '<ActionReference Name="SitDownMove" />')
                    elif new == 'sit':
                        out.append(ind + '<ActionReference Name="SitDownMove" />')
                    else:
                        out.append(ind + '<ActionReference Name="StandUpMove" />')
                state = new
            out.append(line)
        # ends sitting or lying: get up before whatever he does next
        if state != 'stand' and 'Loop="true"' not in head:
            last = max(i for i, l in enumerate(out) if '<ActionReference' in l)
            ind = out[last][:len(out[last]) - len(out[last].lstrip())]
            out.insert(last + 1, ind + '<ActionReference Name="%s" />' % ('StandUpMove' if state == 'sit' else 'LieDownMove'))
        return head + '\n'.join(out) + tail
    return re.sub(r'(<Action Name="[^"]+" Type="Sequence"[^>]*>)(.*?)(</Action>)', fix, xml, flags=re.S)


# Momo's own animation for the standard actions (same names, smoother and alive)
ANIMATIONS = {
    'Stand': ('Stay', [cycle(IDLE)]),
    'Walk': ('Move', [cycle(WALK, -2)]),
    'Run': ('Move', [cycle(RUN, -4)]),
    'Dash': ('Move', [cycle(DASH, -8)]),
    'Sit': ('Stay', [cycle(SIT)]),
    'SitAndLookUp': ('Stay', [cycle(LOOKUP)]),
    'Sprawl': ('Stay', [cycle(NAP)]),
    'GrabWall': ('Stay', [cycle(WALL_HOLD)]),
    'ClimbWall': ('Move', [('#{TargetY &lt; mascot.anchor.y}', cycle(CLIMB, vy=-1)),
                           ('#{TargetY &gt;= mascot.anchor.y}', cycle(CLIMB[::-1], vy=1))]),
    'GrabCeiling': ('Stay', [cycle(CEIL_HOLD, anchor='64,48')]),
    'ClimbCeiling': ('Move', [cycle(CEIL, -1, anchor='64,48')]),
    'Creep': ('Move', [cycle(CREEP[:-1], -1) + '\n' + pose('momo_creep4', 15)]),
    'Falling': ('Embedded', [cycle(FALL)]),
    'Bouncing': ('Animate', [cycle(LAND)]),
    'SitAndDangleLegs': ('Stay', [cycle(DANGLE, anchor='64,112')]),
    'SitAndSpinHeadAction': ('Animate', [cycle(SPIN)]),
    'Resisting': ('Embedded', [cycle(RESIST)]),
}


def set_animation(xml, name, kind, anims):
    m = re.search(r'(<Action Name="%s" Type="%s"[^>]*>)(.*?)(</Action>)' % (name, kind), xml, re.S)
    assert m, 'no action ' + name
    def one(a):
        if isinstance(a, tuple):
            return '\n\t\t\t<Animation Condition="%s">\n%s\n\t\t\t</Animation>' % a
        return '\n\t\t\t<Animation>\n%s\n\t\t\t</Animation>' % a
    body = ''.join(one(a) for a in anims) + '\n\t\t'
    return xml[:m.start(2)] + body + xml[m.end(2):]


def set_look_at_mouse(xml):
    m = re.search(r'(<Action Name="SitAndLookAtMouse"[^>]*>)(.*?)(</Action>)', xml, re.S)
    assert m
    body = ('\n\t\t\t<Animation Condition="#{mascot.environment.cursor.y &lt; mascot.environment.screen.height/2}">\n%s'
            '\n\t\t\t</Animation>\n\t\t\t<Animation>\n%s\n\t\t\t</Animation>\n\t\t') % (cycle(LOOKUP), cycle(SIT))
    return xml[:m.start(2)] + body + xml[m.end(2):]


KLING = os.path.join(HERE, 'pack', 'img', 'Momo', 'kling.json')


def kling_frames(c, name, vx=0, vy=0, reverse=False):
    """A clip's frames as poses: each with its own anchor, shown for `step` ticks."""
    idx = range(c['frames'])
    if reverse:
        idx = reversed(idx)
    return '\n'.join('\t\t\t\t<Pose Image="/k_%s_%02d@2x.png" ImageAnchor="%d,%d" Velocity="%d,%d" Duration="%d" />'
                     % (name, i, c['anchors'][i][0], c['anchors'][i][1], vx, vy, c.get('step', 1)) for i in idx)


def kling_animations():
    """Momo's Kling clips (kling/import_clip.py), as animations for the standard actions."""
    import json
    if not os.path.exists(KLING):
        return {}
    clips = json.load(open(KLING))['clips']

    def frames(name, vx=0, vy=0, reverse=False):
        return kling_frames(clips[name], name, vx, vy, reverse)
    out = {}
    have = lambda *n: all(x in clips for x in n)
    if have('idle'):
        out['Stand'] = ('Stay', [frames('idle')])
    if have('walk'):
        out['Walk'] = ('Move', [frames('walk', -2)])
        out['Run'] = ('Move', [frames('run' if have('run') else 'walk', -4)])
        out['Dash'] = ('Move', [frames('run' if have('run') else 'walk', -8)])
    if have('sit'):
        out['Sit'] = ('Stay', [frames('sit')])
    if have('sitdown'):
        out['SitDownMove'] = ('Animate', [frames('sitdown')])
        out['StandUpMove'] = ('Animate', [frames('sitdown', reverse=True)])
    if have('liedown'):
        out['LieDownMove'] = ('Animate', [frames('liedown')])
    if have('wave'):
        out['WaveHello'] = ('Animate', [frames('wave')])

    if have('lookup'):
        out['SitAndLookUp'] = ('Stay', [frames('lookup')])
    if have('sleep'):
        out['Sprawl'] = ('Stay', [frames('sleep')])
    if have('fall'):
        out['Falling'] = ('Embedded', [frames('fall')])
    if have('jump'):
        out['Jumping'] = ('Embedded', [frames('jump')])
    if have('held'):
        out['Resisting'] = ('Embedded', [frames('held')])
    if have('climb'):
        out['ClimbWall'] = ('Move', [('#{TargetY &lt; mascot.anchor.y}', frames('climb', 0, -1)),
                                     ('#{TargetY &gt;= mascot.anchor.y}', frames('climb', 0, 1))])
        out['GrabWall'] = ('Stay', [frames('climb')])
    if have('hang'):
        out['GrabCeiling'] = ('Stay', [frames('hang')])
        out['ClimbCeiling'] = ('Move', [frames('hang', -1)])
    return out


def clip_for(img):
    """The Kling clip closest to an old drawn picture (so he never switches looks)."""
    n = img.split('/')[-1].replace('.png', '').replace('momo_', '')
    word = ''.join(c for c in n if not c.isdigit())
    num = int(''.join(c for c in n if c.isdigit()) or 0)
    if word == 'shime':
        table = {1: 'idle', 2: 'walk', 3: 'walk', 4: 'fall', 11: 'sit', 15: 'sit', 16: 'sit', 17: 'sit', 18: 'idle',
                 19: 'idle', 20: 'sleep', 21: 'sleep', 22: 'jump'}
        if num in table:
            return table[num]
        if 5 <= num <= 10:
            return 'held'
        if 12 <= num <= 14:
            return 'climb'
        if 23 <= num <= 25:
            return 'hang'
        if 26 <= num <= 29:
            return 'lookup'
        if 30 <= num <= 33:
            return 'sit'
        if 38 <= num <= 41:
            return 'sleep'
        return 'idle'
    return {
        'walk': 'walk', 'run': 'run', 'fall': 'fall', 'held': 'held', 'heldblink': 'held', 'heldsway': 'held',
        'kick': 'held', 'climb': 'climb', 'wallhold': 'climb', 'wallblink': 'climb', 'ceil': 'hang',
        'ceilhold': 'hang', 'ceilblink': 'hang', 'creep': 'sleep', 'nap': 'sleep', 'lookup': 'lookup',
        'lookupblink': 'lookup', 'sit': 'sit', 'sitblink': 'sit', 'tosit': 'sit', 'sityawn': 'sit', 'spin': 'lookup',
        'dizzy': 'sit', 'scratch': 'sit', 'groom': 'sit', 'dangle': 'sit',
    }.get(word, 'idle')


def kling_everywhere(xml):
    """Every animation still showing old drawings gets the closest Kling clip instead."""
    import json
    if not os.path.exists(KLING):
        return xml
    clips = json.load(open(KLING))['clips']

    def fix(m):
        attrs, body = m.group(1) or '', m.group(2)
        poses = re.findall(r'<Pose Image="([^"]+)"[^>]*?Velocity="(-?\d+),(-?\d+)" Duration="(\d+)"', body)
        if not poses or all('/k_' in p[0] for p in poses):
            return m.group(0)
        votes = {}
        for img, _, _, d in poses:
            c = clip_for(img)
            votes[c] = votes.get(c, 0) + int(d)
        clip = max(votes, key=votes.get)
        if clip not in clips:
            clip = 'sit' if clip in ('lookup',) and 'sit' in clips else 'idle'
        if clip not in clips:
            return m.group(0)
        total = sum(int(p[3]) for p in poses) or 1
        vx = round(sum(int(p[1]) * int(p[3]) for p in poses) / total)
        vy = round(sum(int(p[2]) * int(p[3]) for p in poses) / total)
        frames = kling_frames(clips[clip], clip, vx, vy)
        return '<Animation%s>\n%s\n\t\t\t</Animation>' % (attrs, frames)
    return re.sub(r'<Animation((?: [^>]*)?)>(.*?)</Animation>', fix, xml, flags=re.S)


def set_freq(xml, name, f):
    new, n = re.subn(r'(<Behavior Name="%s" Frequency=")[^"]*"' % re.escape(name), r'\g<1>%s"' % f, xml)
    assert n, 'no behaviour ' + name
    return new


def main():
    actions = open(os.path.join(REF, 'default-actions.xml'), encoding='utf-8').read()
    behaviors = open(os.path.join(REF, 'default-behaviors.xml'), encoding='utf-8').read()

    # shorter everyday sits and lie-downs (the long ones are naps now)
    actions = actions.replace(
        '<ActionReference Name="Sit" Duration="${500+Math.random()*1000}"',
        '<ActionReference Name="Sit" Duration="${150+Math.random()*300}"')
    actions = actions.replace(
        '<ActionReference Name="Stand" Duration="${500+Math.random()*1000}"',
        '<ActionReference Name="Stand" Duration="${100+Math.random()*250}"')
    actions = actions.replace(
        '<ActionReference Name="Sprawl" Duration="${500+Math.random()*1000}" />',
        '<ActionReference Name="Sprawl" Duration="${200+Math.random()*400}" />', 1)
    # he doesn't cling for a minute: short holds on walls and ceilings
    for grab in ('GrabWall', 'GrabCeiling', 'GrabIEWall', 'GrabIECeiling'):
        actions = actions.replace(
            '<ActionReference Name="%s" Duration="${500+Math.random()*1000}"' % grab,
            '<ActionReference Name="%s" Duration="${100+Math.random()*300}"' % grab)
    # shorter trips along the ceiling (not the whole screen at a crawl)
    near = ('${Math.max(mascot.environment.workArea.left+64, Math.min(mascot.environment.workArea.right-64, '
            'mascot.anchor.x + (Math.random() &lt; 0.5 ? -1 : 1)*(150+Math.random()*350)))}')
    old = '<ActionReference Name="ClimbCeiling" TargetX="${mascot.environment.workArea.left+64+Math.random()*(mascot.environment.workArea.width-128)}" />'
    assert old in actions
    actions = actions.replace(old, '<ActionReference Name="ClimbCeiling" TargetX="%s" />' % near, 1)
    old = '<ActionReference Name="ClimbCeiling" TargetX="${mascot.lookRight ? mascot.environment.workArea.left+Math.random()*100 : mascot.environment.workArea.right-Math.random*100}" />'
    assert old in actions
    actions = actions.replace(old, '<ActionReference Name="ClimbCeiling" TargetX="${mascot.anchor.x + (mascot.lookRight ? 1 : -1)*(150+Math.random()*350)}" />', 1)
    # a short sneaky crawl, not the whole floor
    old = '<ActionReference Name="Creep" TargetX="${mascot.environment.workArea.left+64+Math.random()*(mascot.environment.workArea.width-128)}" />'
    assert old in actions
    actions = actions.replace(old, '<ActionReference Name="Creep" TargetX="${Math.max(mascot.environment.workArea.left+64, Math.min(mascot.environment.workArea.right-64, mascot.anchor.x + (Math.random() &lt; 0.5 ? -1 : 1)*(100+Math.random()*250)))}" />', 1)
    # wall climbs a few hundred pixels at a time
    old = '<ActionReference Name="ClimbWall" TargetY="${mascot.environment.workArea.top+64 + Math.random()*(mascot.environment.workArea.height-128)}" />'
    assert old in actions
    actions = actions.replace(old, '<ActionReference Name="ClimbWall" TargetY="${Math.max(mascot.environment.workArea.top+64, mascot.anchor.y-150-Math.random()*400)}" />', 1)
    for name, (kind, anims) in ANIMATIONS.items():
        actions = set_animation(actions, name, kind, anims)
    actions = set_look_at_mouse(actions)
    a, b = actions.index('<Action Name="Pinched"'), actions.index('</Action>', actions.index('<Action Name="Pinched"'))
    assert '/shime1.png' in actions[a:b]
    actions = actions[:a] + actions[a:b].replace('/shime1.png', '/momo_held0.png') + actions[b:]
    i = actions.rindex('</ActionList>')
    actions = actions[:i] + MOMO_ACTIONS.replace('DIZZY_POSES', cycle(DIZZY)) + WINDOW_ACTIONS + NEW_MOVES + '\n\t' + actions[i:]
    actions = add_transitions(actions)
    # his Kling clips, where there are some, replace the drawn animations
    for name, (kind, anims) in kling_animations().items():
        actions = set_animation(actions, name, kind, anims)
    actions = kling_everywhere(actions)

    for name, f in FREQUENCIES.items():
        behaviors = set_freq(behaviors, name, f)
    behaviors = behaviors.replace('<Behavior Name="Thrown" Frequency="0" Hidden="true" />', THROWN + '\n\t\t' + WINDOW_BEHAVIORS, 1)
    # Momo's ground behaviours go in the "on the floor or a window top" group
    anchor = '<Behavior Name="SplitIntoTwo"'
    behaviors = behaviors.replace(anchor, MOMO_BEHAVIORS_GROUND.strip() + '\n\t\t\t' + anchor, 1)
    # the zoomies only on the floor proper
    anchor = '<Behavior Name="WalkAlongWorkAreaFloor"'
    behaviors = behaviors.replace(anchor, MOMO_BEHAVIORS_FLOOR.strip() + '\n\t\t\t' + anchor, 1)

    os.makedirs(OUT, exist_ok=True)
    open(os.path.join(OUT, 'actions.xml'), 'w', encoding='utf-8', newline='\n').write(actions)
    open(os.path.join(OUT, 'behaviors.xml'), 'w', encoding='utf-8', newline='\n').write(behaviors)
    print('Momo config written:', OUT)


if __name__ == '__main__':
    main()
