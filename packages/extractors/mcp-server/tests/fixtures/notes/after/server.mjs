// A tiny MCP server for tests: a notes service, spoken to over stdio as newline-delimited JSON-RPC. It depends on
// nothing, so it runs wherever Node does. tools/list answers two tools a page, so a client must follow its cursor.

import {createInterface} from 'node:readline'

const tools = [
  {
    name: 'search_notes',
    title: 'Search notes',
    description: 'Find notes whose text matches a query.',
    inputSchema: {
      type: 'object',
      properties: {
        query: {type: 'string', description: 'Words to look for.'},
        limit: {type: 'integer', minimum: 1, maximum: 50, default: 10, description: 'The most notes to return.'},
        tag: {type: 'string', description: 'Only notes with this tag.'},
      },
      required: ['query'],
    },
    annotations: {readOnlyHint: true},
  },
  {
    name: 'get_note',
    description: 'Read one note by its ID.',
    inputSchema: {
      type: 'object',
      properties: {
        id: {type: 'string', description: 'The note ID.'},
        format: {enum: ['markdown', 'text'], description: 'How to return the note.'},
      },
      required: ['id', 'format'],
    },
    annotations: {readOnlyHint: true},
  },
  {
    name: 'create_note',
    description: 'Create a note.',
    inputSchema: {
      type: 'object',
      properties: {
        title: {type: 'string'},
        body: {type: 'string', description: 'The note, in Markdown.'},
        tags: {type: 'array', items: {type: 'string'}},
      },
      required: ['title', 'body'],
    },
  },
  {
    name: 'delete_note',
    description: 'Delete a note.',
    inputSchema: {
      type: 'object',
      properties: {id: {type: 'string', description: 'The note ID.'}},
      required: ['id'],
    },
    annotations: {destructiveHint: true},
  },
]

const prompts = [
  {
    name: 'summarize_note',
    description: 'Summarize a note in a few sentences, for someone who has not read it.',
    arguments: [
      {name: 'id', description: 'The note to summarize.', required: true},
      {name: 'length', description: 'About how many sentences.'},
    ],
  },
]

const resources = [
  {
    uri: 'notes://index',
    name: 'index',
    title: 'Note index',
    description: 'Every note, by title, newest first.',
    mimeType: 'text/markdown',
  },
]

const resourceTemplates = [
  {uriTemplate: 'notes://note/{id}', name: 'note', description: 'One note.', mimeType: 'text/markdown'},
]

const PAGE = 2

function answer(method, params) {
  switch (method) {
    case 'initialize':
      return {
        protocolVersion: '2025-06-18',
        capabilities: {tools: {}, prompts: {}, resources: {}},
        serverInfo: {name: 'notes', version: '1.1.0'},
        instructions: `Search before reading a note. Notes are kept in ${process.cwd()}/notes.`,
      }
    case 'ping':
      return {}
    case 'tools/list': {
      const start = Number(params?.cursor ?? 0)
      const next = start + PAGE
      return {tools: tools.slice(start, next), ...(next < tools.length ? {nextCursor: String(next)} : {})}
    }
    case 'prompts/list':
      return {prompts}
    case 'resources/list':
      return {resources}
    case 'resources/templates/list':
      return {resourceTemplates}
    default:
      return undefined
  }
}

const send = message => process.stdout.write(`${JSON.stringify({jsonrpc: '2.0', ...message})}\n`)

process.stderr.write('notes: listening on stdio\n')
const lines = createInterface({input: process.stdin})
lines.on('line', line => {
  if (!line.trim()) return
  const message = JSON.parse(line)
  if (message.id === undefined) return
  const result = answer(message.method, message.params)
  if (result === undefined) send({id: message.id, error: {code: -32601, message: `Method not found: ${message.method}`}})
  else send({id: message.id, result})
})
lines.on('close', () => process.exit(0))
