import React from 'react';
import ListTile from './listtile';

function MainPanel() {
    return (
        <div>
            <div className="main-panel-header">
                <h2 className="main-panel-header-title">Installed</h2>
                <ListTile leading="Proton 8.0" installed={true} />
            </div>
            <div className="main-panel-header">
                <h2 className="main-panel-header-title">Available Version</h2>
                <ListTile leading="Proton 8.0" installed={false} />
                <ListTile leading="Proton 8.0" installed={false} />
                <ListTile leading="Proton 8.0" installed={false} />
            </div>
        </div>
    );
}

export default MainPanel;