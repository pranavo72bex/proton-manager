import { addEventListener, callable, definePlugin, removeEventListener, toaster } from "@decky/api";
import { ButtonItem, Field, PanelSection, PanelSectionRow, staticClasses } from "@decky/ui";
import { useEffect, useState } from "react";

type Outdated = { tool: string; installed: string; latest: string };

const outdated = callable<[], Outdated[]>("outdated");
const update = callable<[], string[]>("update");

function Content() {
  const [found, setFound] = useState<Outdated[]>([]);
  const [busy, setBusy] = useState(false);
  const [lines, setLines] = useState<string[]>([]);

  const run = async (work: () => Promise<string[]>, label: string) => {
    setBusy(true);
    setLines([label]);
    try {
      setLines(await work());
    } catch (e) {
      setLines([e instanceof Error ? e.message : String(e)]);
    }
    setBusy(false);
  };
  const check = async () => {
    const tools = await outdated();
    setFound(tools);
    return tools.length ? [] : ["Everything is up to date."];
  };
  const install = async () => {
    const result = await update();
    setFound([]);
    return [...result, "Restart Steam to see new versions."];
  };
  const search = () => run(check, "Checking for updates…");

  useEffect(() => {
    search();
  }, []);

  return (
    <PanelSection>
      {found.map(({ tool, installed, latest }) => (
        <PanelSectionRow key={`${tool} ${installed}`}>
          <Field label={latest} description={`Installed: ${installed}`} />
        </PanelSectionRow>
      ))}
      {lines.map((line, at) => (
        <PanelSectionRow key={at}>
          <Field description={line} />
        </PanelSectionRow>
      ))}
      <PanelSectionRow>
        <ButtonItem layout="below" disabled={busy || !found.length} onClick={() => run(install, "Installing updates…")}>
          Update all
        </ButtonItem>
      </PanelSectionRow>
      <PanelSectionRow>
        <ButtonItem layout="below" disabled={busy} onClick={search}>
          Check for updates
        </ButtonItem>
      </PanelSectionRow>
    </PanelSection>
  );
}

const notify = (versions: string[]) => {
  toaster.toast({ title: "Proton updates available", body: versions.join(", ") });
};

export default definePlugin(() => {
  addEventListener<[string[]]>("updates", notify);
  return {
    name: "Proton Manager",
    titleView: <div className={staticClasses.Title}>Proton Manager</div>,
    content: <Content />,
    icon: (
      <svg viewBox="0 0 24 24" width="1em" height="1em" fill="none" stroke="currentColor" strokeWidth="2">
        <path d="M12 3v12m-5-5 5 5 5-5M4 21h16" />
      </svg>
    ),
    onDismount: () => removeEventListener<[string[]]>("updates", notify),
  };
});
