import React from 'react';

function Settings({ onClose }) {
    return (
        <div>
            <h2>Settings</h2>
            <label>
                Proton Directory:
                <input type="text" />
            </label>
            <button onClick={onClose}>Close</button>
        </div>
    );
}

export default Settings;