import React, { useState } from 'react';
import './App.css';
import Sidebar from './components/Sidebar';
import MainPanel from './components/MainPanel';
import Settings from './components/SettingsPanel';

function App() {
    const [selected, setSelected] = useState("Overview");

    return (
        <div id="App" className='App'>
            <div className='sidebar'>
                <Sidebar selected={selected} onSelect={setSelected} />
            </div>
            <div className='mainPanel'>
                {selected === "Overview" ? <MainPanel /> : <Settings />}
            </div>
        </div>
    );
}

export default App;
