import React, { useState } from 'react';
import Sidebar from './components/SidebarPanel';
import MainPanel from './components/MainPanel';
import InstalledPanel from './components/InstalledPanel';
import DownloadProgress from './components/DownloadProgress';
import Footer from './components/Footer';

function App() {
    const [selected, setSelected] = useState("Overview");
    const [progress, setProgress] = useState(0);
    const [downloading, setDownloading] = useState(false);
    return (
        <div id="App" className="h-screen flex flex-col overflow-hidden">
            <div className="flex flex-1 overflow-hidden">
                <div className="w-1/5 min-w-[120px] bg-[#111922] h-full">
                    <Sidebar selected={selected} onSelect={setSelected} />
                </div>
                <div className="flex-1 bg-[#151f2a] overflow-y-auto">
                    {selected === "Overview"
                        ? <MainPanel
                            progress={progress}
                            setProgress={setProgress}
                            downloading={downloading}
                            setDownloading={setDownloading}
                        />
                        : <InstalledPanel />}
                </div>
            </div>
            <Footer downloading={downloading} progress={progress} setDownloading={setDownloading} />
        </div>
    );
}

export default App;
