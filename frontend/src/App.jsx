import './App.css';
import Sidebar from './components/Sidebar';
import MainPanel from './components/MainPanel';

function App() {
    return (
        <div id="App" style={{ display: 'flex', height: '100vh' }}>
            <div style={{ width: '10%', minWidth: '120px', background: '#1e1e1e' }}>
                <Sidebar />
            </div>
            <div style={{ flex: 1 }}>
                <MainPanel />
            </div>
        </div>
    )
}

export default App;
