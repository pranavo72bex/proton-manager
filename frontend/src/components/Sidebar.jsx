import React from 'react';
import logo from '../assets/images/logo.png';
import "../components/component.css";


function Sidebar({ selected, onSelect }) {
  return (
    <div className='sidebar-header'>
      <div className='sidebar-header-content'>
        <img src={logo} alt="Logo" className='sidebar-logo' />
        <h1 className='sidebar-title'>Sidebar</h1>
      </div>

      <ul className='sidebar-options'>
        <li className={selected === 'Overview' ? "sidebar-option selected" : "sidebar-option"}
          onClick={() => onSelect('Overview')}
        >
          Overview
        </li>
        <li className={selected === 'Settings' ? "sidebar-option selected" : "sidebar-option"}
          onClick={() => onSelect('Settings')}
        >
          Settings
        </li>
      </ul>

    </div>
  )
}

export default Sidebar;