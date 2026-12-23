import * as fs from 'node:fs';
import * as os from 'node:os';
import * as path from 'node:path';
import * as vscode from 'vscode';
import { LanguageClient, type LanguageClientOptions, type ServerOptions } from 'vscode-languageclient/node';

/** The section of the settings of the extension. */
const SECTION = 'protoPacket';

/** The setting of the path of the compiler. */
const COMPILER_PATH = 'compilerPath';

/** The names of the compiler's executable, on Unix and on Windows. */
const COMPILERS = ['packet', 'packet.exe'];

/** The command that installs the compiler. */
const INSTALL_COMMAND = 'cargo install proto-packet-cli';

/** The client of the language server, while it runs. */
let client: LanguageClient | undefined;

/**
 * Starts the language server of the `packet` compiler, which VS Code does when a schema file is opened.
 *
 * The server starts again when the path of the compiler changes, or with the restart command.
 */
export async function activate(context: vscode.ExtensionContext): Promise<void> {
  context.subscriptions.push(
    vscode.commands.registerCommand('protoPacket.restart', restart),
    vscode.workspace.onDidChangeConfiguration(async (event: vscode.ConfigurationChangeEvent) => {
      if (event.affectsConfiguration(`${SECTION}.${COMPILER_PATH}`)) {
        await restart();
      }
    }),
  );
  await start();
}

/** Stops the language server. */
export async function deactivate(): Promise<void> {
  await stop();
}

/** Starts the language server, or says how to install the compiler when it isn't found. */
async function start(): Promise<void> {
  const compiler: string | undefined = findCompiler();
  if (compiler === undefined) {
    void compilerNotFound();
    return;
  }
  const server: ServerOptions = { command: compiler, args: ['lsp'] };
  const options: LanguageClientOptions = { documentSelector: [{ scheme: 'file', language: 'pps' }] };
  client = new LanguageClient('protoPacket', 'ProtoPacket', server, options);
  await client.start();
}

/** Stops the language server, if it runs. */
async function stop(): Promise<void> {
  const running: LanguageClient | undefined = client;
  client = undefined;
  await running?.stop();
}

/** Stops the language server and starts it again. */
async function restart(): Promise<void> {
  await stop();
  await start();
}

/**
 * Finds the path of the compiler, which is `undefined` if it isn't installed.
 *
 * The compiler is at the path of the settings, or else on the `PATH`, or in the folder that `cargo install` puts it in.
 */
function findCompiler(): string | undefined {
  const configured: string = vscode.workspace.getConfiguration(SECTION).get<string>(COMPILER_PATH, '').trim();
  if (configured !== '') {
    return isExecutable(configured) ? configured : undefined;
  }
  const folders: string[] = (process.env['PATH'] ?? '').split(path.delimiter).filter((folder: string) => folder !== '');
  folders.push(path.join(os.homedir(), '.cargo', 'bin'));
  for (const folder of folders) {
    for (const name of COMPILERS) {
      const candidate: string = path.join(folder, name);
      if (isExecutable(candidate)) {
        return candidate;
      }
    }
  }
  return undefined;
}

/** Checks if the `file` is a file that can be run. */
function isExecutable(file: string): boolean {
  try {
    fs.accessSync(file, fs.constants.X_OK);
    return fs.statSync(file).isFile();
  } catch {
    return false;
  }
}

/** Says that the compiler isn't found, and how to install it or set its path. */
async function compilerNotFound(): Promise<void> {
  const setPath: string = 'Set Path';
  const copy: string = 'Copy Install Command';
  const message: string = `Install the ProtoPacket compiler with \`${INSTALL_COMMAND}\`, or set its path, to check & format the schema files.`;
  const choice: string | undefined = await vscode.window.showWarningMessage(message, setPath, copy);
  if (choice === setPath) {
    await vscode.commands.executeCommand('workbench.action.openSettings', `${SECTION}.${COMPILER_PATH}`);
  } else if (choice === copy) {
    await vscode.env.clipboard.writeText(INSTALL_COMMAND);
  }
}
