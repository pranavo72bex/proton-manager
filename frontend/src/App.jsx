import './App.css';
import Sidebar from './components/Sidebar';
import MainPanel from './components/MainPanel';

function App() {
    return (
        <div id="App" className='App'>
            <div className='sidebar'>
                <Sidebar />
            </div>
            <div className='mainPanel'>
                <MainPanel />
            </div>
        </div>
    )
}

export default App;
