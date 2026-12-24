# Changes

## 0.10.0: A computer made of cells

- **A computer that runs a program you type.** Press `C`. 3,953 cells of wire, and one rule for all of them: a cell lights up if one or two of its neighbors did (the rule is WireWorld, by Brian Silverman). The lights are the ones of binary numbers. Four numbers go round and round in a loop of wire, which is the memory; one adder, a place for the sum and the decisions of `if` are made of the same cells. Only the program comes from outside, as lights put in at the ends of nine wires, like a punched tape. All that is computed is computed by the cells.
- **Eight programs, and yours.** Counting, Fibonacci, a product, squares, the common divisor of two numbers, a division, a square root. `E` changes any of them or begins your own: four names, whole numbers up to 8191, plus, minus, `if`, and a `loop`. A line that is wrong is named, with what is wrong with it. Yours is kept by itself. `Z` goes close enough to see each light run.
- Checked with 2,000 random programs, each run by the cells and by plain arithmetic, with the same results. In the emulator, at one instruction a cycle, it is 11,000 generations a second, and 15,000 at speed 9; a number has 14 bits, a bit takes 42 generations, so that is about 25 numbers a second through the adder. The real device will be slower.
- **Fixed: each use of the page for files kept 48 KB for good.** Since 0.5. The network takes up to 20 seconds to let go of a connection, and Life forgot the thread that waited for it. After four files it had 488 KB in all instead of 360. Now a tiny thread waits, the large one goes at once, and the page shuts at once too.
- **Fixed: work lost without a word when the storage is full.** Seven ways to leave a page saved nothing and didn't say so. Now each says it, on the page you land on.
- **Less memory at the worst moment, counted again with more in it.** Pages handed out by Xous in the emulator, on top of the 80 KB from before Life begins: at most 284 KB, with the adder, the computer, puzzles, the hunt, a crowded world and the film with sound, and 280 with the page for files in a network, four times in a row, leaving Life and coming back in between. What 0.8 said (272) had left out the adder with sound, which took 336. Small things have a place of their own in memory now, so they don't cut the large gaps in two, and the thread for sound needs 69 KB of its stack instead of 86.
- For who sees Life for the first time: the film says the whole rule, also that a cell dies. No key is offered that does nothing. Four hints in the puzzles were cut off at the edge, and so were the longest rules.
- Long random runs: 3,200 worlds with every sort of edge and 1,000 endless boards, under random rules, all as the plain way has them.
- Everything from 0.1 to 0.9 opens.

## 0.9.0: Puzzles and hunts

- **Twelve puzzles.** Press `Q`. A dotted frame, a few cells to put in it, and something to bring about: four that stand still, one straw too many, stop the glider, turn it, dam the stream of a gun, make seven cells last for 5,000 generations. `F1` runs it, and it is judged by what happens: a solution nobody thought of counts. `H` gives a hint, and after that `S` shows one way, which doesn't count as yours. Your cells and the fewest you needed are kept.
- **The hunt.** Press `H` and leave the device on the table. It makes small random boards, most of them the same on both sides, runs each until it settles and puts what is left under the microscope. What beats or flies is kept with its period and how often it was seen. `↑` `↓` go through the finds, Enter takes one out alone. What the library doesn't have is called "No name here": somebody may know it all the same.
- A hundred boards bring a pulsar as a rule. On a Mac, 40,000 of them brought 26 kinds, eleven of those without a name here, one with a period of 4. In the emulator, at one instruction a cycle, it was six boards a second, about 20,000 in an hour. The real device will be slower.
- Everything from 0.1 to 0.8 opens.

## 0.8.0: Machines

- **Logic made of gliders.** Press `K`. A gun is a stream of gliders, and a stream is a 1. Where two streams cross, both are gone. That is all there is, and it is enough: a clock, NOT, NOR, OR, AND, XOR, a half adder, and an adder of 27 guns that works out 1 + 1 + 1. `A` `B` `C` turn the switches while it runs, a lamp says 1 or 0, and the line below says how long the news still flies. The adder needs up to 1,860 generations for an answer: 19 seconds at speed 9, in an emulator at one instruction a cycle.
- **Take them apart, wire your own.** `E` puts a machine on the bench. Everything has its place there, 30 cells from the next, and wherever two streams cross they cross cleanly. `G` puts a gun, `A` `B` `C` a gun with a switch (twice: the other way round), `O` an eater, `L` a lamp, `T` turns, `D` takes away, `U` undoes. The dots show where the streams will fly. Your machine is kept by itself.
- **Fixed: worlds with edges that touch lost births.** Since 0.2, what came in over an edge where nothing had been before could go wrong, mostly for a few things in a large world. A test with small things and large worlds now watches it.
- **Crowded worlds are smoother.** They open closer, and when a picture is too much to paint at once it comes in strips, and the screen says so. Measured in an emulator at one instruction a cycle, with sound: six to eight new pictures a second in all of them, where it was two to five. In strips, a picture is about half of the sky.
- **Rules of your own can't flash either.** A world that would turn bright and dark all the time shows every second generation, just as fast, and says so.
- **Less memory, honestly counted.** Until now only what the app asked for was counted, and on a Mac. Now the pages that Xous has really given it are, in the emulator: 272 KB at the worst moment that was tried, the threads for sound and for files included, on top of the 80 that are there before Life begins. 0.7 took about 350 with sound, not the 294 it said.
- Everything from 0.1 to 0.7 opens.

## 0.7.0: Sound

- **The pulse of a universe as music.** Press `P`. A line goes over the sky from left to right, and what lives under it sounds: small bells, high above and low below. Under them beats a heart, and the more cells are alive, the higher its tone. A mark on the line shows each tone as it sounds. Glider guns keep a rhythm, spirals roll, and a soup slowly comes to rest.
- **Never louder than you like**: ↑ ↓ choose one of eight volumes, and no sample ever goes past it, however much is alive. **Never faster**: ← → choose the tempo of the line, from one and a half steps a second to six. The speed of the universe doesn't change it.
- It is off when Life opens, always. Volume and tempo stay as you left them. It rings out when the universe stands still, and it is silent while you draw, use the microscope or have the page for files open.
- Sound needs memory of its own. What is alive goes first: a pattern that needs all the memory switches the sound off, and says so.
- Everything from 0.1 to 0.6 opens.
- Memory: under 300 KB with sound too, 294 at the worst moment that was tried (counted by a test on a Mac, with the 96 KB for the thread that plays; in the emulator that thread used 84).
- Speed, in an emulator of the device at one instruction a cycle (the real one will be slower): seven to fifteen new pictures a second with sound, and two to five in the crowded worlds. The sound itself never had a gap, not even there. The engines are the ones of 0.6.

## 0.6.0: Rules of your own

- **Other rules, other worlds.** Press `U`: 21 rules, each alive below the list as you go through it. A shape that copies itself, spirals, mazes, diamonds, a sky that boils over. Enter runs one, and everything works as before: time back and forward, leaps, zoom, drawing, your shelf.
- **Make your own.** Choose with how many neighbors a cell is born and with how many it lives on, and see at once what comes of it. `E` begins with the rule you are looking at. Yours is remembered.
- **More than two kinds of cells.** Under some rules a cell doesn't go at once but fades, for up to six generations, and is in the way while it does. It is drawn smaller the longer ago it died, and as a thin line where cells are small. Such worlds have 160 by 200 cells and always an edge.
- ← → choose what a rule begins with: what shows it best, random cells, or your own board. Backspace brings your board back, at the generation it was.
- **Worlds that wrap or end**: `W` now has two more, a ring (left and right touch, above and below there is nothing) and a twisted one, where what leaves at the top comes back below, mirrored.
- Files, drawings and your shelf carry their rule: RLE with up to eight kinds of cells, .cells and .mc with two. Files for other rules open now. A rule under which the whole empty sky would light up is refused, with a sentence that says so.
- The library, its names and the records are for Life only. The microscope looks at other worlds too, as long as nothing fades there, but knows no names.
- Everything from 0.1 to 0.5 opens.
- Speed, in an emulator of the device at one instruction a cycle (the real one will be slower): worlds with fading cells go about 300 generations a second. Four to seven new pictures a second in the crowded ones, and two at the highest speed. Life itself is a few percent slower step by step than in 0.5 (the acorn 820 generations a second), and leaps as before.
- Memory: under 300 KB, as before.

## 0.5.0: The microscope

- **What is this?** Press `I`. Everything on the board is taken out and watched alone, and you get a list: how many of each, its name, its period or its speed. It knows a thing whichever way round it lies and whatever moment it is in, and parts that need each other, such as the four of a glider gun, count as one.
- ↑ ↓ choose a kind, and each of its kind gets a frame in the sky. ← → go from one to the next. Enter takes that one out alone, and Backspace brings you back to the same board at the same generation.
- **It says only what it has seen.** Period and speed are measured there and then; the name comes from the library. What the library doesn't have is called "No name here", what never comes back to how it is now "Still changing", and what touches an edge "At the edge". Things that leave a trail (puffers, rakes) and guns with a beat over 130 stay "Still changing" for now, and so does what isn't sorted out after three seconds of thinking.
- It found mistakes in the library: "Three blinkers and a pulsar" had two, and four oscillators found for 0.4 are known ones side by side. Corrected.
- **The door works on Xous.** In 0.4 opening the page for files cut the connection it needed. Tried now on the real Xous in an emulator with a network: opened four times in a row, files out and in.
- All of the app now takes less than 300 KB at any time, the door included. 0.4 could take 310, and 64 more while the door was open.
- **The opening film keeps moving** while the camera pulls back. Crowds that are too far away for single cells are gray, darker or lighter by how much lives there.
- A change of all the screen, such as night to day, comes once a second at most, however fast you press. The last press counts.

## 0.4.0: The library

- **140 machines**, found by name or by what they do: press `M` and type `acorn`, `gun`, `ship c/7`, `period 5` or `1970`. Each one is alive below the list, with who found it and when. Where that isn't sure, nothing is said. No fact in it is copied: a test runs every machine and measures its period, its speed, its growth or how long it lasts.
- Six of them turned up in a search made for this app. They may have names elsewhere.
- **Files in and out**: `G`, and a computer in the same network can get the pattern as it is now, as RLE, .cells or .mc, and send one back. A macrocell file may hold more cells than anybody could list, and it leaps. A file that is damaged, or for another rule, is refused with a sentence that says why, and nothing changes.
- **Your own shelf**: `S` keeps what you see under a name you choose. It is in the library with everything else. F2 there throws away, after asking.
- The speed it shows is what it really reaches. 0.3 could say 320 a second when it was 200.
- Your drawing, your records and night or day from 0.1, 0.2 and 0.3 are where you left them.
- Memory: up to 310 KB at the worst moment, when the largest file comes in while the largest pattern is running. Counted on a Mac by a test that fails at 320.
- Up to ten new pictures a second, in the list too. Speed is what it was in 0.3, measured again after a fault in the emulator was repaired: the acorn 850 generations a second step by step, and a million generations of the gun in 1.3 seconds.

## 0.3.0: Leaps

- **Leap ahead**: `L`, a number, Enter. A glider gun jumps a million generations in about a second, and a million million soon after. Any key stops it on the way.
- **Speeds that double**: `+` goes on after `9`, twice as fast each time.
- **It is honest about it.** The line below says whether it goes in leaps and how long they are, or step by step and why: too much chaos, too many different places, or walls. If it can't keep up it says what you asked for and what you get, and on a long way how long it will still take.
- **A new opening film.** Watch it to the end. Then press Enter: it is all really there, and you can go anywhere in it.
- The chart tells billions apart.
- Messages go away with the next key.
- Up to ten new pictures a second, which is the pace the fast speeds ask for. Before, the time a picture took came on top of that. When most of the screen changes at once, as in one part of the film, it is about one a second: that is the limit against flashing at work.
- Measured in an emulator of the device at one instruction a cycle (the real one will be slower): the gun leaps a million generations in 1.3 seconds and then a hundred billion in 1.8.
- Memory, screens included: up to 275 KB for everything that comes with the app. 0.2 needed 133: the rest is room for the leaps.

## 0.2.0: No edges

- **The universe has no edges any more.** A pattern gets as much room as it needs, and gliders really fly away. The board of 0.1 is still there, for every pattern: `W` gives you edges that touch, or walls.
- **Zoom**, from one cell as large as a fingertip to a dot that is millions of cells wide. `Z` closer, `X` farther, the arrows look around, and a ruler says how far it is across. Left alone, the camera stays with the pattern by itself; `F` shows everything.
- **It opens with a film**: five cells, one simple rule, and then the camera pulls back.
- **Night**: light cells on a dark sky. `N` gives you paper again, and it is remembered.
- **Back as far as you like.** `,` goes one generation back and `<` a hundred, all the way to the beginning. 0.1 forgot after a while.
- **Nothing flashes.** Every picture is checked before it is shown: no large part of the screen turns light and dark more than three times a second, however fast the board or your fingers are.
- Settled is said when it is true for a universe without edges too: when the number of cells repeats, even while gliders fly on. If something never ends, it says how it grows.
- Keys that changed: the arrows move the camera, so speed is on `1` to `9`, and going back and forward on `,` and `.`.
- Your drawing and your records from 0.1 are where you left them.
- Speed, measured in an emulator of the device at one instruction a cycle (the real one will be slower): the acorn 795 generations a second, a random soup 1,650.
- Memory, screens included: up to 133 KB for everything that comes with the app, and up to 295 KB when a huge pattern fills all there is. Counted on a Mac by a test that fails at 320 KB.

## 0.1.0

- A living board that opens by itself, ten patterns, a snowflake for every day, an editor, records, and the way back.
