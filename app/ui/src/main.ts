import "./tokens.css";
import "./app.css";
// First, so that its listeners see every error and CSP violation of a smoke run, and it reads the page as it
// arrived.
import { restartInNero, settled } from "./lib/smoke";

import { mount } from "svelte";

import App from "./App.svelte";
import { sampleDemo } from "./lib/demo/sources";
import { catalog } from "./lib/i18n";
import {
  checkForUpdate,
  closeDaily,
  copyContextPack,
  decideGate,
  deferGate,
  getAppInfo,
  getBrief,
  getConsoleFeed,
  getControllerStatus,
  getDaily,
  getLevers,
  getMachineSections,
  getProjectLevers,
  getSettings,
  getSnapshot,
  getTask,
  getSession,
  getSessionTranscript,
  getStory,
  getTimeline,
  installUpdate,
  leaveIdea,
  listProjects,
  listSessions,
  openExternalLink,
  openSession,
  stopSession,
  setBudgetLevers,
  releaseSession,
  setControllerState,
  setDailiesSchedule,
  startDailies,
  setProjectLevers,
  setSettings,
  getDailiesSchedule,
  getDailiesFile,
  getGithub,
  getPrograms,
  confirmPrograms,
  getSetupStatus,
  runFirstProjectStep,
  runSetupStep,
} from "./lib/ipc";
import { draw } from "./lib/look";
import { Updates } from "./lib/updates.svelte";

async function start(): Promise<void> {
  const [info, settings] = await Promise.all([getAppInfo(), getSettings()]);
  if (info.smoke && (await restartInNero(settings, info.configured ? "#/brief" : "#/setup/welcome"))) {
    return;
  }
  // index.html arrived drawn in these already (settings.rs); this only confirms them.
  draw(settings);
  const strings = catalog(info.language, info.product_name);
  document.documentElement.lang = strings.language;
  document.title = strings.message("app-title");
  // A machine with no tracker's configuration starts in the guided setup (#483), unless an address asks for a screen.
  if (!info.configured && location.hash.replace(/^#\/?/, "") === "") {
    location.hash = "#/setup/welcome";
  }
  const target = document.getElementById("root");
  if (!target) {
    throw new Error("index.html has no #root");
  }
  mount(App, {
    target,
    props: {
      strings,
      catalogFor: (language) => catalog(language, info.product_name),
      product: info.product_name,
      load: getBrief,
      loadMachine: getMachineSections,
      decisionSource: { task: getTask, decide: decideGate, copy: copyContextPack, defer: deferGate },
      dailySource: { read: getDaily, close: closeDaily },
      settings,
      save: setSettings,
      levers: {
        read: getLevers,
        projects: getProjectLevers,
        setProject: setProjectLevers,
        setBudget: setBudgetLevers,
        dailies: getDailiesSchedule,
        setDailies: setDailiesSchedule,
        startDailies,
        dailiesFile: getDailiesFile,
        programs: getPrograms,
        confirmPrograms,
        github: getGithub,
      },
      updates: new Updates({ version: info.version, check: checkForUpdate, install: installUpdate }),
      moviola: { projects: listProjects, timeline: (project: string) => getTimeline(project), snapshot: getSnapshot, story: getStory },
      consoleSource: { feed: getConsoleFeed, act: setControllerState, status: getControllerStatus, release: releaseSession },
      sessionSource: {
        projects: listProjects,
        leave: leaveIdea,
        view: getSession,
        open: openSession,
        page: getSessionTranscript,
        stop: stopSession,
        list: listSessions,
      },
      openLink: openExternalLink,
      host: info.host,
      ghUrl: info.gh_url,
      setupSource: { status: getSetupStatus, run: runSetupStep, first: runFirstProjectStep },
      configured: info.configured,
      // The guided demo (#845): opened by a click only, on the sample project, with no command of the app.
      demo: sampleDemo,
      onsettled: () => {
        // The first screen drawn is the brief: what app-smoke compares with the CLI. The screens after it are the
        // views the smoke run shows (lib/smoke.ts).
        if (info.smoke) {
          settled(strings);
        }
      },
    },
  });
}

void start();
