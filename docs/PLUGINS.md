# How plugins can grow

The [README](../README.md#plugins) says how to write a plugin, and [DESIGN.md](DESIGN.md#plugins) how Smooth runs one. This page is about the years after
that: what has to be right on the first day, how something is added later, and what people are likely to ask for.

**The format does not have to be finished, it has to be able to grow.** Everything can be added later, and even taken back, except for one thing: what an
old Smooth does with a newer plugin. That Smooth is on somebody's computer, and nobody can change it any more.

## What has to be right on the first day

1. **What Smooth does not understand costs only itself.** An unknown word, a wrong value or a row of a new `kind` is left out, and everything else is shown.
   `errors.txt` names it, so nobody has to guess why something is missing.
2. **Smooth does not guess either.** A number where a text belongs is left out, not turned into one. What works by accident would have to work for good.
3. **A line is the whole state of the island.** Nothing is put together from several lines. A line with nothing but unknown words is something else from
   later, and changes nothing.
4. **A plugin can say what it is no use without**, as in `needs = ["panel.picture"]`. This is read before the rest of `plugin.toml`, and an older Smooth asks
   for an update instead of showing an empty island. The names are the same as in `errors.txt`.
5. **A plugin is told only what it has asked for.** Today that is a click on something with an `id`, or on an island without a panel. More may stand next
   to `click` one day, so it has to be read as JSON and not compared as a text.

That is all that is fixed: these five rules, `click`, eight words for a line (`icon`, `text`, `panel`, and in a row `title`, `sub`, `chart`, `url` and `id`)
and four for `plugin.toml` (`name`, `about`, `command` and `needs`).

## How a word is added

- **It says what something is, never how it looks.** Not red but `bad`, not a ring but a share of 0.81, not "on the right" but "this number matters most". How
  that looks is up to Smooth, and may change with every version.
- **It comes with a plugin that needs it**, and one at a time, because each has to look right on a lying and an upright bar, from right to left and in a
  contrast theme.
- **It never changes its meaning.** If it was a mistake it goes, and a better one gets another name. By the first rule that costs a plugin this one part, not
  its island.
- **It can be tried out.** The README marks it as new for a month, and until then it may go again. It has its final name from the beginning.
- **The format has no number.** A second one would mean two formats to look after, and `needs` says better what is missing.

## What 0.7.0 would have done to it

Islands still change a lot, and 0.7.0 was the hardest test so far: 537 commits, with 1,640 changed lines in `views/bar.rs` alone. A plugin written for 0.6.0
would have noticed this much of it:

| New in 0.7.0 | For a plugin |
|---|---|
| From right to left, and the digits of a region | nothing to do, the painter sees to it |
| Contrast themes | nothing to do, it names no colours |
| Two ends of the bar, other islands on each screen, a strip of glass | nothing to do, it names no places |
| Touch | nothing to do, its rows are rows like any other |
| An upright bar, and short forms of everything that is measured | the icon fits, a text of 40 letters does not. It cannot say yet which number matters |

One word was missing, not another format. Two plugins that were written before the upright bar, a weather radar and a list of pull requests to review, run on
0.7.1 without a change. So islands need not have settled before other programs can fill them, as long as those say what they mean and Smooth decides how it looks.

## What people will ask for

These are wishes from issues and pull requests, most of them for an island of its own. None of it is there yet, and it is not a plan. It is here to see
whether such wishes fit in. The first word is the one that most of them need.

| Word | It says | Wanted for |
|---|---|---|
| `readings` | the numbers behind the `text`, each with a `value` ("61°") or a `share` (0 to 1), and an `icon`, a `label` and a `tone` where they help. The same words can stand at the end of a row | batteries of mice and headphones (#1552, #1575, #1873), sensors (#116, #2032), the health of services (#1494), scores (#1217), a phone (#317, #1502), downloads (#1461) |
| `tone` | `good`, `warn`, `bad` or `on` | a lamp (#341), an air conditioner (#1546) |
| `buttons`, `switch`, `slider`, `field` | something to press, to turn on, to set or to write in. It comes back as `click`, with a `value` | an answer to Claude Code (#1412), an air conditioner (#1546), headphones (#1552), to-dos (#83) |
| `image` | a picture from the folder of the plugin. An older Smooth shows the `icon` | the cover of a game (#1461), the badge of a team (#1217) |
| `tell` | something for the pill, once, with an `id` | a goal (#1217), a question that waits (#1412) |
| `lasts` | for how many seconds this is true. After that the numbers are unknown, not old | sensors (#116) |
| `kind` of a row | `head`, `tiles` or `picture`. Without it, it is a row like today | the two plugins above |
| `replaces` in `plugin.toml` | what of Smooth it stands in for, such as `weather`. Its panel opens there instead, with its own name on top, and a row of the kind `original` is what Smooth itself would have shown. When the plugin ends, the panel of Smooth is back | the radar above the forecast, weather from another source (#2051) |
| `islands` | several islands of one program | sensors (#2032) |
| `every` and `options` in `plugin.toml` | how often a script is run, so that it need not wait in memory, and what the settings show for the plugin | scripts, the two plugins above |

For example, though all of it in one line:

```json
{"icon": "🔋", "text": "Mouse 81%, headphones 12%",
 "readings": [{"icon": "🖱", "share": 0.81, "label": "Mouse"},
              {"icon": "🎧", "share": 0.12, "tone": "bad", "label": "Headphones"}]}
```

An older Smooth shows the text. A newer one makes two rings of it, two numbers or, on an upright bar, whatever has room there. It writes the percent sign where
the language has it, and tells a screen reader the names. The plugin says the same to all of them.

## What stays out

- **Drawing.** No colours, sizes, fonts or HTML: every new look of Smooth would break something there. A plugin that needs more opens a window of its own.
- **Code inside Smooth.** A bad plugin can end only itself, and it should stay like that.
- **Parts of a plugin in a panel of Smooth.** Nobody could change such a panel any more without asking which plugin breaks, and nobody would see whose part it
  is. A plugin has a panel of its own, or replaces a whole one.
- **Other engines for what Smooth does itself**, such as recognising speech (#1787). That is a setting, not an island.
- **Secrets in `options`**, because `config.toml` is a plain text file.

## Others have been here

- The bar of i3 has read lines of JSON from other programs since 2012 and sends clicks back in the same way, and the bar of sway reads the same lines. The
  [version](https://i3wm.org/docs/i3bar-protocol.html) of that format is still 1: whatever was added, an older bar skips.
- Wayland gave its drafts names of their own. Programs came to rely on them, so few drafts were ever finished, and today a draft
  [keeps its name](https://gitlab.freedesktop.org/wayland/wayland-protocols).
- [Adaptive Cards](https://learn.microsoft.com/en-us/adaptive-cards/rendering-cards/implement-a-renderer) leave out what a program does not know, too, and a card
  can say what it requires. But a card also says how it is laid out, so every plugin would look like itself and not like Smooth.
