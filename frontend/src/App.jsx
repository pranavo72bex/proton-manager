import React, { useState } from 'react';
import Sidebar from './components/SidebarPanel';
import MainPanel from './components/MainPanel';
import InstalledPanel from './components/InstalledPanel';

function App() {
    const [selected, setSelected] = useState("Overview");

    return (
        <div id="App" className='h-screen flex overflow-hidden'>
            <div className='w-1/5 min-w-[120px] bg-[#111922] h-screen'>
                <Sidebar selected={selected} onSelect={setSelected} />
            </div>
            <div className='flex-1 bg-[#151f2a] overflow-y-auto'>
                {selected === "Overview" ? <MainPanel /> : <InstalledPanel />}
            </div>
        </div>
    );
}

export default App;
