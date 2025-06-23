import React from 'react';
import logo from '../assets/images/logo.png';
import "../components/component.css";


function Sidebar() {
  return (
    <div className='sidebar-header'>
      <img src={logo} alt="Logo" className='sidebar-logo' />
      <h1 className='sidebar-title'>Sidebar</h1>
    </div>
  )
}

export default Sidebar;