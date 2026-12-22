# lumap: TouchDesigner starter. Your picture on the mapped wall, your room in TouchDesigner.
#
# How to use it
#   1. In TouchDesigner, make a Text DAT, paste all of this into it, right-click it, Run Script.
#   2. A component called "lumap" appears beside the Text DAT. Open it: its example picture is
#      already on its way to lumap over Spout.
#   3. In lumap, under Interactive, Game Mode, For game developers, tick
#      "Show a game's picture on the walls (Spout)".
#
# Run it again whenever the room or the projectors change. It keeps the picture you chose and
# puts its own nodes back as they were, so keep your own work outside the "lumap" component.
#
# Written from Derivative's documentation for the 2025 builds of TouchDesigner on Windows.
# The guide: https://tochi-mba.github.io/lumap/docs/developers/touchdesigner.html

# The folder of the Complete Game Kit. lumap fills this in when it writes the kit. With none, the
# picture is 1920 x 1080 and there is no plan of the room to draw on.
KIT = ""


# Everything is inside one function, so that it works wherever TouchDesigner runs it from.
def build_lumap(kit, me, app, licenses):
    import json
    import os

    # What each message of lumap becomes in the "room" CHOP, one name for each number in it.
    # {} is the hand, the seat or the zone; - is left out; + counts how often the message came.
    callbacks = r'''
import re

MESSAGES = {
    '/lumap/stage/audio/beat': 'beat',
    '/lumap/stage/audio/energy': 'energy',
    '/lumap/stage/audio/bands': 'low mid high',
    '/lumap/stage/audio/heard': 'heard',
    '/lumap/stage/hand/<n>': 'hand{}_x hand{}_y hand{}_pinch hand{}_seen hand{}_depth hand{}_sure',
    '/lumap/stage/point/0': 'light_x light_y light_strength light_seen',
    '/lumap/stage/touch/<id>': '- - touch_{}_strength touch_{}',
    '/lumap/zone/<id>': 'zone_{}',
    '/lumap/stage/pointer/<n>': 'pointer{}_x pointer{}_y pointer{}_aiming pointer{}_trigger pointer{}_r pointer{}_g pointer{}_b',
    '/lumap/player/<seat>/here': 'player{}_here',
    '/lumap/player/<seat>/colour': 'player{}_r player{}_g player{}_b',
    '/lumap/player/<seat>/move': 'player{}_stick_x player{}_stick_y',
    '/lumap/player/<seat>/press': 'player{}_press',
    '/lumap/gamepad/steer': 'phone_steer',
    '/lumap/gamepad/pointer': 'phone_pointer',
    '/lumap/gamepad/launch': '+phone_launch',
    '/lumap/gamepad/restart': '+phone_restart',
    '/lumap/hello': '+lumap_hello',
}


def names_for(address):
    # The names of the message at this address, or none when it is not in the list.
    parts = address.split('/')
    for pattern, names in MESSAGES.items():
        wanted = pattern.split('/')
        if len(wanted) != len(parts):
            continue
        if all(w == p or w.startswith('<') for w, p in zip(wanted, parts)):
            which = [p for w, p in zip(wanted, parts) if w.startswith('<')]
            which = re.sub('[^A-Za-z0-9_]', '_', which[0]) if which else ''
            return [name.replace('{}', which) for name in names.split()]
    return []


def say(table, name, value):
    if table.row(name) is None:
        table.appendRow([name, value])
    else:
        table[name, 1] = value


def onReceiveOSC(dat, rowIndex, message, bytes, timeStamp, address, args, peer):
    table = dat.parent().op('room_table')
    heard = list(zip(names_for(address), args))
    # What has gone away keeps its last place, so that nothing jumps into a corner.
    gone = any(n.endswith(('_seen', '_aiming')) and v < 0.5 for n, v in heard)
    for name, value in heard:
        if name == '-' or (gone and name.endswith(('_x', '_y'))):
            continue
        if name.startswith('+'):
            name = name[1:]
            before = table.row(name)
            value = 1 if before is None else float(before[1].val) + 1
        elif name.endswith('_y') and address.startswith('/lumap/stage/'):
            # lumap counts down from the top, TouchDesigner up from the bottom.
            value = 1 - value
        say(table, name, round(value, 4))
    if address == '/lumap/hello':
        # lumap asks once a second whether it is heard.
        dat.parent().op('answer_lumap').sendOSC('/game/hello', [1])
'''

    notes = []

    # The room, from the kit.
    stage = {}
    if kit:
        try:
            with open(os.path.join(kit, 'stage.json'), encoding='utf-8') as f:
                stage = json.load(f)
        except (OSError, ValueError) as why:
            notes.append(
                'stage.json could not be read (%s). Export the kit from lumap again. '
                'Until then the picture is 1920 x 1080.' % why
            )
    full = (int(stage.get('canvas_width') or 1920), int(stage.get('canvas_height') or 1080))
    sender = stage.get('spout_sender') or 'lumap-game'
    port = int(stage.get('osc_port') or 9001)

    # The free licence stops at 1280 x 1280: keep the shape, make it smaller.
    w, h = full
    if licenses.isNonCommercial and max(full) > 1280:
        w, h = [max(1, round(side * 1280 / max(full))) for side in full]
        notes.append(
            'This free TouchDesigner draws at most 1280 x 1280, so the picture is %d x %d and '
            'not %d x %d. It fits the wall the same and is less sharp.' % (w, h, *full)
        )

    home = me.parent().op('lumap')
    if home is None:
        home = me.parent().create('baseCOMP', 'lumap')
        home.nodeX, home.nodeY = me.nodeX + 200, me.nodeY
    elif not home.isCOMP:
        raise RuntimeError('Something else here is called "lumap". Rename it and run this again.')

    def node(kind, name, x, y):
        # The node of this name, made when it is not there. True when it is new.
        found = home.op(name)
        if found is not None:
            return found, False
        made = home.create(kind, name)
        made.nodeX, made.nodeY = x, y
        return made, True

    def put(where, **settings):
        for name, value in settings.items():
            par = where.par[name]
            if par is None:
                notes.append('%s has no setting "%s" in this build.' % (where.name, name))
            else:
                par.val = value

    def follow(where, **settings):
        for name, expression in settings.items():
            par = where.par[name]
            if par is None:
                notes.append('%s has no setting "%s" in this build.' % (where.name, name))
            else:
                par.expr = expression

    def in_pixels(where, *names):
        for name in names:
            par = where.par[name]
            labels = [] if par is None else [str(label).lower() for label in par.menuLabels]
            if 'pixels' in labels:
                par.menuIndex = labels.index('pixels')
            else:
                notes.append('%s: choose Pixels for "%s" by hand.' % (where.name, name))

    def wire(where, *sources):
        for i, source in enumerate(sources):
            where.inputConnectors[i].connect(source)

    size = dict(outputresolution='custom', resolutionw=w, resolutionh=h)

    # The room: messages in, a table of them, and the table as channels.
    table, new = node('tableDAT', 'room_table', 200, 400)
    if new:
        table.clear()
    ready = ['beat', 'energy', 'low', 'mid', 'high', 'heard', 'lumap_hello']
    ready += ['light_x', 'light_y', 'light_strength', 'light_seen']
    ready += ['hand%d_%s' % (n, what) for n in (0, 1) for what in ('x', 'y', 'pinch', 'seen')]
    ready += [
        'player%d_%s' % (seat, what)
        for seat in (1, 2, 3, 4)
        for what in ('here', 'stick_x', 'stick_y', 'press', 'r', 'g', 'b')
    ]
    for name in ready:
        if table.row(name) is None:
            table.appendRow([name, 0])
    room, _ = node('dattoCHOP', 'room', 400, 400)
    put(room, dat=table, output='chanperrow', firstrow='values', firstcolumn='names')
    script, _ = node('textDAT', 'from_lumap_callbacks', 0, 250)
    script.text = callbacks.lstrip()
    answer, _ = node('oscoutDAT', 'answer_lumap', 200, 250)
    put(answer, address='127.0.0.1', port=9000)
    ears, _ = node('oscinDAT', 'from_lumap', 0, 400)
    put(ears, port=port, callbacks=script, maxlines=20)

    # The example: a disc that follows the first hand and swells on the beat, and a smaller one
    # that the first controller moves. With no hand in sight the big disc wanders by itself.
    disc, _ = node('circleTOP', 'hand_disc', 0, 0)
    put(disc, fillcolorr=0.91, fillcolorg=0.44, fillcolorb=0.17, fillalpha=1)
    seen = "op('room')['hand0_seen'] > 0.5"
    follow(
        disc,
        centerx="(op('room')['hand0_x'] - 0.5 if %s else 0.3 * math.sin(absTime.seconds * 0.5)) * %d"
        % (seen, w),
        centery="(op('room')['hand0_y'] - 0.5 if %s else 0.2 * math.sin(absTime.seconds * 0.8)) * %d"
        % (seen, h),
        radiusx="(0.08 + 0.05 * op('room')['beat'] + 0.03 * op('room')['energy']) * %d" % h,
        radiusy="(0.08 + 0.05 * op('room')['beat'] + 0.03 * op('room')['energy']) * %d" % h,
    )
    pad, _ = node('circleTOP', 'controller_disc', 0, -150)
    put(pad, fillalpha=1, radiusx=round(0.05 * h), radiusy=round(0.05 * h))
    follow(
        pad,
        centerx="op('room')['player1_stick_x'] * 0.45 * %d" % w,
        centery="op('room')['player1_stick_y'] * 0.45 * %d" % h,
        fillcolorr="op('room')['player1_here'] * op('room')['player1_r']",
        fillcolorg="op('room')['player1_here'] * op('room')['player1_g']",
        fillcolorb="op('room')['player1_here'] * op('room')['player1_b']",
    )
    for circle in (disc, pad):
        in_pixels(circle, 'centerunit', 'radiusunit')
        put(circle, bgcolorr=0, bgcolorg=0, bgcolorb=0, bgalpha=1, **size)
    example, _ = node('compositeTOP', 'example', 200, 0)
    wire(example, disc, pad)
    put(example, operand='maximum')

    # The way to the wall: the picture you choose, on black, at the size lumap wants.
    yours, new = node('selectTOP', 'your_picture', 400, 0)
    if new:
        put(yours, top=example)
    black, _ = node('constantTOP', 'black', 400, -150)
    put(black, colorr=0, colorg=0, colorb=0, alpha=1, **size)
    wall, _ = node('overTOP', 'wall_picture', 600, 0)
    wire(wall, yours, black)
    put(wall, size='input2', prefit='fill', format='rgba8fixed', **size)
    wall.viewer = True
    spout, _ = node('syphonspoutoutTOP', 'to_lumap', 800, 0)
    wire(spout, wall)
    put(spout, sendername=sender, active=1)

    # The room to draw on: the photo from the film kit when it is there, else the plan. It is
    # only for your eyes: nothing here goes to the wall.
    pictures = [os.path.join(kit, name) for name in ('room-backdrop.png', 'stage_template.png')]
    pictures = [path for path in pictures if kit and os.path.isfile(path)]
    if pictures:
        guide, _ = node('moviefileinTOP', 'guide', 600, -300)
        put(guide, file=pictures[0].replace(os.sep, '/'))
        guide.par.reloadpulse.pulse()
        both, _ = node('compositeTOP', 'see_on_the_room', 800, -300)
        wire(both, wall, guide)
        put(both, operand='add', size='input1', prefit='fill')
        both.viewer = True
    elif not kit:
        notes.append(
            'No kit folder: the picture is 1920 x 1080. Export the Complete Game Kit from lumap '
            'and use the script in its touchdesigner folder to get your own size and room.'
        )

    print('lumap: ready in %s (TouchDesigner %s).' % (home.path, app.build))
    print('lumap: sending "%s", %d x %d. Listening on port %d.' % (sender, w, h, port))
    for note in notes:
        print('lumap: ' + note)


build_lumap(KIT, me, app, licenses)
