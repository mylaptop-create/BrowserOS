/**
 * tabs (11), tab_groups (6) and windows (5) cases. Page/window handles
 * these cases open are cleaned up per case when that is part of the
 * behavior under test; group effects are observed through the tools
 * themselves (`tab_groups list` is the read-back).
 */

import type { ContractCase } from './cases'
import { expectError, expectOk, parsePageId, waitUntil } from './helpers'
import { textOf } from './mcp-client'

/**
 * `tab_groups` responses render as `grouped into [<id>] "<title>" …`;
 * the id is a string in the contract schema (never pass a number).
 */
function parseGroupId(text: string): string {
  const match = text.match(/\[([^\]]+)\]/)
  if (!match) throw new Error(`no group id in: ${text.slice(0, 200)}`)
  return match[1]
}

/**
 * The line naming one group in a `tab_groups` reply or list read-back:
 * `[<id>] "<title>" (<color>)…`. Colour must be asserted on the group's own
 * line — the same colour on some other group in the same list must not
 * pass for this one.
 *
 * Exact-colour assertions are deliberate guards: against a Chromium whose
 * CDP handler shifts tab-group colours they fail, and that failure is the
 * point. Do not loosen them to "any colour" (or skip them) until the
 * handler behind `Browser.createTabGroup`/`updateTabGroup` is fixed.
 */
function findGroupLine(text: string, groupId: string): string | undefined {
  return text.split('\n').find((entry) => entry.includes(`[${groupId}]`))
}

function groupLine(text: string, groupId: string): string {
  const line = findGroupLine(text, groupId)
  if (!line) {
    throw new Error(`group ${groupId} missing from: ${text.slice(0, 400)}`)
  }
  return line
}

/** Fails unless `groupId`'s own line in `text` carries `(<color>)`. */
function expectGroupColor(
  text: string,
  groupId: string,
  color: string,
  context: string,
): void {
  const line = groupLine(text, groupId)
  if (!line.includes(`(${color})`)) {
    throw new Error(`${context}: group ${groupId} is not (${color}): ${line}`)
  }
}

/**
 * The page ids one group lists on its own line
 * (`[<id>] "<title>" (<color>) pages: 12, 13`, `pages: (none)` when empty),
 * or `undefined` when the group is absent from `text`. Read from that group's
 * line alone: pages of a neighbouring group never count for this one.
 */
function groupPageIds(text: string, groupId: string): number[] | undefined {
  const line = findGroupLine(text, groupId)
  const match = line?.match(/pages: ([0-9]+(?:, [0-9]+)*|\(none\))\s*$/)
  if (!match) return undefined
  return match[1] === '(none)' ? [] : match[1].split(', ').map(Number)
}

/**
 * Fails unless `groupId`'s own line names `title` and lists exactly the
 * `expected` pages. Title and membership both come off that one line, so a
 * same-titled or same-pages neighbour cannot stand in for this group.
 */
function expectGroup(
  text: string,
  groupId: string,
  title: string,
  expectedPages: number[],
  context: string,
): void {
  const line = groupLine(text, groupId)
  if (!line.includes(`"${title}"`)) {
    throw new Error(`${context}: group ${groupId} is not "${title}": ${line}`)
  }
  const pages = groupPageIds(text, groupId)
  if (pages === undefined) {
    throw new Error(`${context}: group ${groupId} lists no pages: ${line}`)
  }
  const want = [...expectedPages].sort((a, b) => a - b)
  const got = [...pages].sort((a, b) => a - b)
  if (got.join(',') !== want.join(',')) {
    throw new Error(
      `${context}: group ${groupId} holds pages [${got.join(', ')}], expected [${want.join(', ')}]: ${line}`,
    )
  }
}

export const tabsCases: ContractCase[] = [
  {
    name: 'tabs: new page opens with auto-context',
    smoke: true,
    async run(ctx) {
      const result = await ctx.mcp.callTool('tabs', {
        action: 'new',
        url: ctx.fixture('/links.html'),
      })
      const text = expectOk(result, 'tabs new')
      const page = parsePageId(result)
      if (
        !text.includes(`opened page ${page}`) ||
        !text.includes(`[Page ${page} snapshot]`)
      ) {
        throw new Error(`tabs new omitted Rust auto-context: ${text}`)
      }
    },
  },
  // A new tab opens on about:blank and loads its URL the way navigate does, so the reply
  // reports how the load went and the attached snapshot is always of the page.
  {
    name: 'tabs: new page on a slow server snapshots the page, not the blank tab',
    async run(ctx) {
      const result = await ctx.mcp.callTool('tabs', {
        action: 'new',
        url: ctx.fixture('/slow/links.html'),
      })
      const text = expectOk(result, 'tabs new on a slow server')
      const page = parsePageId(result)
      try {
        if (!text.includes('Form page')) {
          throw new Error(
            `tabs new snapshotted before the page arrived: ${text}`,
          )
        }
      } finally {
        await ctx.mcp.callTool('tabs', { action: 'close', page })
      }
    },
  },
  ...(
    [
      [
        'whose host does not resolve stays open and names the failure',
        () => 'https://nowhere.invalid/',
        ['net::ERR_NAME_NOT_RESOLVED', 'The tab stays open'],
      ],
      [
        'on a file reports the download',
        (fixture: (path: string) => string) => fixture('/files/report.txt'),
        ['downloaded', 'stayed on about:blank'],
      ],
      [
        'answering 404 reports the status',
        (fixture: (path: string) => string) => fixture('/sdk-missing.html'),
        ['(HTTP 404)'],
      ],
    ] as const
  ).map(
    ([label, url, expected]): ContractCase => ({
      name: `tabs: new page ${label}`,
      async run(ctx) {
        const result = await ctx.mcp.callTool('tabs', {
          action: 'new',
          url: url(ctx.fixture),
        })
        const text = expectOk(result, `tabs new ${label}`)
        const page = parsePageId(result)
        try {
          for (const part of expected) {
            if (!text.includes(part)) {
              throw new Error(`tabs new did not say "${part}": ${text}`)
            }
          }
          const listed = expectOk(
            await ctx.mcp.callTool('tabs', { action: 'list' }),
            'tabs list',
          )
          if (!listed.includes(`[${page}]`)) {
            throw new Error(`page ${page} did not stay open: ${listed}`)
          }
        } finally {
          await ctx.mcp.callTool('tabs', { action: 'close', page })
        }
      },
    }),
  ),
  {
    name: 'run: browser.open returns the page even when its URL cannot load',
    async run(ctx) {
      const result = await ctx.mcp.callTool('run', {
        code: `const page = await browser.open('https://nowhere.invalid/');
          const id = page.id;
          await page.close();
          return typeof id;`,
      })
      const text = expectOk(result, 'run open')
      if (!text.includes('number')) {
        throw new Error(`browser.open did not return a page: ${text}`)
      }
    },
  },
  {
    name: 'tabs: list shows own pages with urls',
    smoke: true,
    async run(ctx) {
      const page = await ctx.openPage(ctx.fixture('/links.html'))
      const text = expectOk(await ctx.mcp.callTool('tabs', { action: 'list' }))
      if (!text.includes(`${page}`) || !text.includes('/links.html')) {
        throw new Error(`tabs list is missing page ${page}: ${text}`)
      }
    },
  },
  {
    name: 'tabs: active reports the user tab, never an agent-opened page',
    async run(ctx) {
      // Agents cannot request a foreground tab, so the page opened here must
      // stay out of `tabs active`; the user's tab keeps that role.
      const page = await ctx.openPage(ctx.fixture('/form.html'))
      const text = expectOk(
        await ctx.mcp.callTool('tabs', { action: 'active' }),
        'tabs active',
      )
      if (!text.startsWith('Active page:')) {
        throw new Error(`tabs active did not report a page: ${text}`)
      }
      if (text.includes(`[${page}]`)) {
        throw new Error(`agent-opened page became active: ${text}`)
      }
    },
  },
  {
    name: 'tabs: new page stays inactive and hidden is rejected',
    async run(ctx) {
      const result = await ctx.mcp.callTool('tabs', {
        action: 'new',
        url: ctx.fixture('/links.html'),
      })
      expectOk(result, 'tabs new')
      const opened = parsePageId(result)
      const active = expectOk(
        await ctx.mcp.callTool('tabs', { action: 'active' }),
      )
      if (active.includes(`[${opened}]`)) {
        throw new Error(`background page became active: ${active}`)
      }
      expectError(
        await ctx.mcp.callTool('tabs', {
          action: 'new',
          url: ctx.fixture('/links.html'),
          hidden: true,
        }),
        'tabs new hidden',
      )
      // Track for cleanup — openPage was bypassed to call the tool directly.
      await ctx.mcp.callTool('tabs', { action: 'close', page: opened })
    },
  },
  {
    name: 'tabs: close own page removes it from the list',
    async run(ctx) {
      const page = await ctx.openPage(ctx.fixture('/links.html'))
      expectOk(
        await ctx.mcp.callTool('tabs', { action: 'close', page }),
        'tabs close',
      )
      await waitUntil(async () => {
        const text = textOf(await ctx.mcp.callTool('tabs', { action: 'list' }))
        return !text.includes(`[${page}]`) && !text.includes(`page ${page}`)
      }, 'closed page to leave the tab list')
    },
  },
  {
    name: 'tabs: closing a nonexistent page errors',
    async run(ctx) {
      expectError(
        await ctx.mcp.callTool('tabs', { action: 'close', page: 99_999 }),
        'tabs close on missing page',
      )
    },
  },

  // tab_groups ------------------------------------------------------------
  {
    name: 'tab_groups: tabs new auto-creates the session group',
    async run(ctx) {
      await ctx.openPage(ctx.fixture('/links.html'))
      // Group effects run async after the response; read back until visible.
      let groups = ''
      await waitUntil(async () => {
        groups = expectOk(
          await ctx.mcp.callTool('tab_groups', { action: 'list' }),
        )
        return groups.includes('claw-contract/')
      }, 'the convo tab group to appear')
    },
  },
  {
    name: 'tab_groups: create groups real pages',
    async run(ctx) {
      // The requested colour is asserted on the create reply and on the
      // list read-back for each of blue/red/green: `createTabGroup`
      // auto-assigns a colour, so the requested one only survives if the
      // tool applies it to the new group. Fresh pages per colour keep the
      // groups independent of one another, and each group gets its own title
      // so an assertion can only be reading the group this round created.
      for (const color of ['blue', 'red', 'green'] as const) {
        const title = `contract-group-${color}`
        const pages = [
          await ctx.openPage(ctx.fixture('/links.html')),
          await ctx.openPage(ctx.fixture('/form.html')),
        ]
        const created = expectOk(
          await ctx.mcp.callTool('tab_groups', {
            action: 'create',
            pages,
            title,
            color,
          }),
          'tab_groups create',
        )
        const groupId = parseGroupId(created)
        expectGroupColor(created, groupId, color, 'tab_groups create reply')
        // Creating a group is only worth a case if the pages it was given
        // became its members: the reply's group must list exactly them.
        expectGroup(created, groupId, title, pages, 'tab_groups create reply')
        // Group effects settle after the reply, so read back until this
        // group's own line lists both pages, then pin identity and
        // membership to that line.
        let list = ''
        await waitUntil(async () => {
          list = expectOk(
            await ctx.mcp.callTool('tab_groups', { action: 'list' }),
            'tab_groups list',
          )
          const listed = groupPageIds(list, groupId)
          return (
            listed !== undefined && pages.every((page) => listed.includes(page))
          )
        }, `group "${title}" to list both of its pages`)
        expectGroupColor(list, groupId, color, 'tab_groups create list')
        expectGroup(list, groupId, title, pages, 'tab_groups create list')
      }
    },
  },
  {
    name: 'tab_groups: update retitles and recolors',
    async run(ctx) {
      const page = await ctx.openPage(ctx.fixture('/links.html'))
      const created = expectOk(
        await ctx.mcp.callTool('tab_groups', {
          action: 'create',
          pages: [page],
          title: 'before-update',
          color: 'red',
        }),
      )
      const groupId = parseGroupId(created)
      // The colour requested at create time is the colour read back.
      expectGroupColor(created, groupId, 'red', 'tab_groups create reply')
      expectGroupColor(
        expectOk(await ctx.mcp.callTool('tab_groups', { action: 'list' })),
        groupId,
        'red',
        'tab_groups create list',
      )
      const updated = expectOk(
        await ctx.mcp.callTool('tab_groups', {
          action: 'update',
          groupId,
          title: 'after-update',
          color: 'blue',
          collapsed: true,
        }),
        'tab_groups update',
      )
      expectGroupColor(updated, groupId, 'blue', 'tab_groups update reply')
      let list = ''
      await waitUntil(async () => {
        list = expectOk(
          await ctx.mcp.callTool('tab_groups', { action: 'list' }),
        )
        return list.includes('after-update') && !list.includes('before-update')
      }, 'group update to be visible')
      expectGroupColor(list, groupId, 'blue', 'tab_groups update list')
      // Each further recolour round-trips exactly — blue above, then
      // green and red here; none may drift to a neighbouring colour.
      for (const color of ['green', 'red'] as const) {
        const recolored = expectOk(
          await ctx.mcp.callTool('tab_groups', {
            action: 'update',
            groupId,
            color,
          }),
          'tab_groups recolor',
        )
        expectGroupColor(recolored, groupId, color, 'tab_groups recolor reply')
        expectGroupColor(
          expectOk(await ctx.mcp.callTool('tab_groups', { action: 'list' })),
          groupId,
          color,
          'tab_groups recolor list',
        )
      }
    },
  },
  {
    name: 'tab_groups: ungroup releases pages without closing them',
    async run(ctx) {
      const page = await ctx.openPage(ctx.fixture('/links.html'))
      const created = expectOk(
        await ctx.mcp.callTool('tab_groups', {
          action: 'create',
          pages: [page],
          title: 'to-ungroup',
        }),
      )
      parseGroupId(created)
      expectOk(
        await ctx.mcp.callTool('tab_groups', {
          action: 'ungroup',
          pages: [page],
        }),
        'tab_groups ungroup',
      )
      await waitUntil(async () => {
        const list = expectOk(
          await ctx.mcp.callTool('tab_groups', { action: 'list' }),
        )
        return !list.includes('to-ungroup')
      }, 'ungrouped group to disappear')
      const tabs = expectOk(await ctx.mcp.callTool('tabs', { action: 'list' }))
      if (!tabs.includes('/links.html')) {
        throw new Error('ungroup closed the page it should have released')
      }
    },
  },
  {
    name: 'tab_groups: close closes the group and its pages',
    async run(ctx) {
      const page = await ctx.openPage(ctx.fixture('/links.html'))
      const created = expectOk(
        await ctx.mcp.callTool('tab_groups', {
          action: 'create',
          pages: [page],
          title: 'to-close',
        }),
      )
      const groupId = parseGroupId(created)
      expectOk(
        await ctx.mcp.callTool('tab_groups', { action: 'close', groupId }),
        'tab_groups close',
      )
      await waitUntil(async () => {
        const tabs = textOf(await ctx.mcp.callTool('tabs', { action: 'list' }))
        return !tabs.includes(`[${page}]`) && !tabs.includes(`page ${page}`)
      }, 'group close to close its pages')
    },
  },
  {
    name: 'tab_groups: list reflects only live groups',
    async run(ctx) {
      const text = expectOk(
        await ctx.mcp.callTool('tab_groups', { action: 'list' }),
        'tab_groups list',
      )
      if (text.includes('to-close') || text.includes('after-update')) {
        throw new Error(`closed groups remained in the list: ${text}`)
      }
    },
  },

  // windows ---------------------------------------------------------------
  {
    name: 'windows: list shows at least one window',
    async run(ctx) {
      const text = expectOk(
        await ctx.mcp.callTool('windows', { action: 'list' }),
        'windows list',
      )
      if (!/\d/.test(text)) {
        throw new Error(`windows list did not contain a window id: ${text}`)
      }
    },
  },
  {
    name: 'windows: create opens an ordinary window',
    async run(ctx) {
      const created = expectOk(
        await ctx.mcp.callTool('windows', { action: 'create' }),
        'windows create',
      )
      const windowId = Number(created.match(/\b(\d+)\b/)?.[1])
      if (!Number.isFinite(windowId)) {
        throw new Error(`windows create did not return an id: ${created}`)
      }
      expectOk(
        await ctx.mcp.callTool('windows', { action: 'close', windowId }),
        'windows close',
      )
    },
  },
  {
    name: 'windows: retired activate action is rejected',
    async run(ctx) {
      const error = expectError(
        await ctx.mcp.callTool('windows', {
          action: 'activate',
          windowId: 99_999,
        }),
        'windows activate',
      )
      if (!error.includes('unknown variant `activate`')) {
        throw new Error(`unexpected windows activate error: ${error}`)
      }
    },
  },
  {
    name: 'windows: retired hidden controls are rejected',
    async run(ctx) {
      expectError(
        await ctx.mcp.callTool('windows', {
          action: 'create',
          hidden: true,
        }),
        'windows create hidden',
      )
      expectError(
        await ctx.mcp.callTool('windows', {
          action: 'set_visibility',
          windowId: 99_999,
          visible: false,
        }),
        'windows set_visibility',
      )
    },
  },
  {
    name: 'windows: close removes the window',
    async run(ctx) {
      const created = expectOk(
        await ctx.mcp.callTool('windows', { action: 'create' }),
      )
      const windowId = Number(created.match(/\b(\d+)\b/)?.[1])
      expectOk(
        await ctx.mcp.callTool('windows', { action: 'close', windowId }),
        'windows close',
      )
      await waitUntil(async () => {
        const list = expectOk(
          await ctx.mcp.callTool('windows', { action: 'list' }),
        )
        return !list.includes(`${windowId}`)
      }, 'closed window to leave the list')
    },
  },
]
