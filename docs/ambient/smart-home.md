---
updated: 2026-12-22
related: [automations.md, automation-recipes.md, ../rig/camera.md]
---
# Connect your smart home

Let your doorbell start a rule in lumap, let a rule switch your lights, and decide what a show may call.

**Before you start:** open **Perform** and find **Smart Home & Webhooks** in the right panel. lumap has to be on
the same home network as the thing you connect. For other services to reach lumap, the
[phone remote](../interactive/phone-remote.md) has to be on: **Copy webhook URL** is there only then.

## Let another service start a rule

Home Assistant, a phone shortcut or any service that can call a web address can tell lumap that something
happened. Such a call is a **webhook**.

1. Press **+ Add inbound webhook**. lumap makes one with its own secret.
2. Press **Copy webhook URL** and paste it into the other service, as an address to POST to.
3. Press **Copy secret** and give that to the service too, in the header `X-Webhook-Secret` (for
   `/api/notify`, use **Copy notify key** instead; both keys stay in this computer's settings).
4. In **Ambient**, make a rule whose WHEN is *Inbound webhook*. See [Automations](automations.md).

When the service calls, the rule runs, and its live trace says so.

To use a secret of your own, type it in *Shared secret (kept private)*. A webhook with no secret answers
nobody: its card says *No secret: off until you set one*.

## Let a rule call your smart home

1. Press **+ Add Home Assistant**, or **+ Add webhook** for anything else.
2. Fill in its address and, for Home Assistant, an access token you made there.
3. Press **Test connection**.
4. In a rule, press *+ Call Home Assistant / Webhook* under **THEN DO**.

Only addresses on your home network work. To reach one outside it, open *Advanced network settings* and tick
*Allow internet addresses outside my home network*. The addresses where cloud computers keep their own secrets are
blocked either way.

## What a show may call from your computer

A show somebody sent you can hold rules and Wall Buttons that call an address on your home network. lumap makes
none of those calls until you say yes on this computer.

1. Open the show. If it wants to call something, a window asks: *This show asks for your say*.
2. Read each call. It says what it does, what it sends, whether your access token goes with it, and the
   address.
3. Tick the ones you want. Every box starts off.
4. Press **Save my choices**. What you left unticked stays off and is not asked again. **Ask me later** keeps
   everything off until you answer.

A yes counts for that address, that Home Assistant service and exactly that message. If the show later names another,
lumap asks again.

- **A rule that waits:** it says *Waiting for you* on its card. **Answer now** opens the window. The check before you go
  live has a line for it too.
- **To change your mind:** look at *What this show may call* on the same card, with **Allow** and
  **Stop allowing** for each call.
- **An address you type yourself:** that counts as a yes.
- **During a show:** lumap never asks. The call is not made, not even later, and the question comes when the
  show is over.
- **Only you can say yes.** You have to be at the computer. A phone that moves this computer's pointer can
  only say no.

**Warning:** if your access token would go to an address outside your home network, the question says that it
travels unencrypted. Others on the way could read it.

The same window asks about
[a camera at an address](../rig/camera.md#a-camera-at-an-address-waits-for-your-yes), and about another computer that a show's
game sends messages to. Those two answers count for every show on this computer. A widget's
*Allow internet fetch* has [its own tick](../rig/camera.md#agreed-to-on-this-computer-for-this-show). Pictures,
films, songs and folders on another computer or at a web address are never opened.

## Your access token stays on this computer

The Home Assistant token is kept on this computer and never in a show. It belongs to the one address you typed
it for. **Forget token** removes it. An address that says which home it is, such as your own internet name, is kept
here too, so you type it again on another computer.

It is plain text in `this-computer.toml`, in the settings folder. In the usual folder only your Windows account
can read it. If you moved that folder, others may be able to, and the card says so.

A show saved by an older lumap may still hold a token. When you open it, lumap asks whether to keep the token
on this computer. Tick that if the show is yours. Until you answer, lumap holds the token without using it. It leaves
the show the next time you save, whatever you answered.

**Warning:** every copy of that show you already shared still holds the token. Make a new one in Home
Assistant and delete the old one.

## If it goes wrong

- **Test connection says it failed:** check the address and the token, and that both computers are on the same
  network.
- **The rule does not run when the service calls:** check that it sends the right secret: a wrong one is refused, and
  only the service hears of it. A webhook with no secret at all says so in lumap's status line.
- **A call is never made:** look for *Waiting for you* on the rule's card.
- **lumap asks the same thing at every start:** it could not write your answers to the settings folder, and
  says so.

## How it works

The address is `POST /api/hook/<id>`. The secret can also come as `Authorization: Bearer` or as `?secret=`.
lumap does not follow a redirect: an answer that sends the call elsewhere counts as a failure.
`lumap migrate` and `lumap import-mapping` leave an old token out as well. They do not write over a show that
holds one: give them another file with `--out`.

## Related

- [Three automations to start with](automation-recipes.md)
- [The phone remote](../interactive/phone-remote.md)
